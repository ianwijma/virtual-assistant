import type { Pose } from "@heem/bridge";
import {
  type VRM,
  type VRMHumanBoneName,
  VRMLoaderPlugin,
  VRMUtils,
} from "@pixiv/three-vrm";
import {
  Box3,
  Color,
  DirectionalLight,
  HemisphereLight,
  type Mesh,
  type MeshStandardMaterial,
  type Object3D,
  PerspectiveCamera,
  Scene,
  type SkinnedMesh,
  SRGBColorSpace,
  type Texture,
  TextureLoader,
  Vector3,
  WebGLRenderer,
} from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { FlightShadow } from "./flight-shadow";

const FOV = 28;
/** Springs are stepped at a fixed rate, whatever the frame rate. */
const SPRING_STEP_SECONDS = 1 / 60;
/**
 * Longest frame time that is simulated; a longer pause is cut short. A sleeping
 * figure has a frame every 0.2 s, and its springs keep up with it.
 */
const MAX_FRAME_SECONDS = 0.3;
/** The lowest point of the bob of a flight, as a share of its highest. */
const BOB_SHARE = 0.6;

export interface FigureViewOptions {
  dark?: boolean;
  /** What the camera shows: the whole figure, or only its face. Default: the whole figure. */
  framing?: "whole" | "face";
}

/**
 * Draws one VRM figure on a canvas: the scene (an even fill, a key light from
 * above and in front, a camera framing the whole figure), the pose it is
 * given, the springs and the look-at.
 */
export class FigureView {
  private readonly renderer: WebGLRenderer;
  private readonly scene = new Scene();
  private readonly camera = new PerspectiveCamera(FOV, 1, 0.01, 100);
  private readonly fill = new HemisphereLight(0xffffff, 0xd9dde6, 2.4);
  private readonly key = new DirectionalLight(0xffffff, 1.7);
  private readonly bounds = new Box3();
  private readonly framing: "whole" | "face";
  /** Where the hips stand in the model's rest pose, in metres. */
  readonly restHipsPosition: [number, number, number] = [0, 0, 0];
  private vrm: VRM | null = null;
  private springTime = 0;
  /** Every node of the loaded file by the name the file gives it. */
  private readonly namedNodes = new Map<string, Object3D>();
  /** The rotation each named node has in the file, as x, y, z, w. */
  private readonly namedRest = new Map<string, number[]>();
  /** The extra bones the last pose set, to put back to rest when a pose omits them. */
  private drivenNames = new Set<string>();
  /** The optional parts that are hidden now. */
  private hiddenNames: string[] = [];
  private latestLook = 0;
  /** How far the body is above its place on the floor, in metres. */
  private raised = 0;
  /** The height the camera leaves room for, in metres. */
  private raisedMost = 0;
  /** Where the feet stand and how wide the figure is there, for its shadow. */
  private readonly restBottom = new Vector3();
  private readonly shadow = new FlightShadow();

  constructor(
    private readonly canvas: HTMLCanvasElement,
    options: FigureViewOptions = {},
  ) {
    this.framing = options.framing ?? "whole";
    this.renderer = new WebGLRenderer({
      canvas,
      alpha: true,
      antialias: true,
    });
    this.renderer.outputColorSpace = SRGBColorSpace;
    this.key.position.set(0.6, 1.6, 2.2);
    this.scene.add(this.fill, this.key, this.shadow.mesh);
    this.setDark(options.dark ?? false);
    this.resize();
  }

  /** Lower and cooler light for the dark theme. */
  setDark(dark: boolean) {
    this.fill.color = new Color(dark ? 0x9fb0d6 : 0xffffff);
    this.fill.groundColor = new Color(dark ? 0x5a6585 : 0xd9dde6);
    this.fill.intensity = dark ? 1.5 : 2.4;
    this.key.color = new Color(dark ? 0xc4d2ff : 0xffffff);
    this.key.intensity = dark ? 1.1 : 1.7;
  }

  /** Load a .vrm file; a figure loaded before is removed. */
  async load(modelBytes: Uint8Array): Promise<void> {
    const loader = new GLTFLoader();
    loader.register((parser) => new VRMLoaderPlugin(parser));
    const buffer = modelBytes.buffer.slice(
      modelBytes.byteOffset,
      modelBytes.byteOffset + modelBytes.byteLength,
    ) as ArrayBuffer;
    const gltf = await loader.parseAsync(buffer, "");
    const vrm = gltf.userData.vrm as VRM | undefined;
    if (!vrm) throw new Error("the model is not a VRM file");
    this.removeFigure();
    vrm.scene.traverse((node) => {
      node.frustumCulled = false;
    });
    this.scene.add(vrm.scene);
    this.vrm = vrm;
    // three.js cleans node names (the dots go), so the nodes are found again by the
    // names the file gives them: the ones the pose and the hidden parts use.
    const fileNodes = (gltf.parser.json.nodes ?? []) as { name?: string }[];
    for (const [object, association] of gltf.parser.associations) {
      const index = (association as { nodes?: number }).nodes;
      const name = index === undefined ? undefined : fileNodes[index]?.name;
      if (name && (object as Object3D).isObject3D) {
        this.namedNodes.set(name, object as Object3D);
        this.namedRest.set(name, (object as Object3D).quaternion.toArray());
      }
    }
    vrm.update(0);
    vrm.humanoid
      .getNormalizedBoneNode("hips")
      ?.position.toArray(this.restHipsPosition);
    vrm.scene.updateMatrixWorld(true);
    this.bounds.setFromObject(vrm.scene, true);
    this.bounds.getCenter(this.restBottom).setY(this.bounds.min.y);
    if (this.framing === "face") this.boundFace(vrm);
    this.resize();
  }

  /**
   * Show the chosen look: hide the named meshes (optional parts the choices do
   * not show) and give materials another texture, the PNG of a colour, by the
   * material's name. A texture that cannot be read leaves the colour there is.
   * Of two calls the last one wins, whichever is read first.
   */
  async setLook(
    hiddenParts: string[],
    textures: Map<string, Uint8Array>,
  ): Promise<void> {
    const vrm = this.vrm;
    if (!vrm) return;
    const request = ++this.latestLook;
    const read = await Promise.all(
      [...textures].map(async ([materialName, png]) => {
        const url = URL.createObjectURL(
          new Blob([new Uint8Array(png)], { type: "image/png" }),
        );
        try {
          const texture = await new TextureLoader().loadAsync(url);
          return { materialName, texture };
        } catch {
          return null;
        } finally {
          URL.revokeObjectURL(url);
        }
      }),
    );
    // Another look was asked for, or the figure was removed.
    const outdated = request !== this.latestLook || this.vrm !== vrm;
    for (const one of read) {
      if (!one) continue;
      if (outdated) one.texture.dispose();
      else this.replaceTexture(vrm, one.materialName, one.texture);
    }
    if (outdated) return;
    for (const name of this.hiddenNames) {
      const node = this.namedNodes.get(name);
      if (node) node.visible = true;
    }
    for (const name of hiddenParts) {
      const node = this.namedNodes.get(name);
      if (node) node.visible = false;
    }
    this.hiddenNames = hiddenParts;
  }

  private replaceTexture(vrm: VRM, materialName: string, texture: Texture) {
    const replaced = new Set<Texture>();
    vrm.scene.traverse((node) => {
      const mesh = node as Mesh;
      if (!mesh.isMesh) return;
      for (const material of [mesh.material].flat()) {
        if (material.name !== materialName) continue;
        const coloured = material as MeshStandardMaterial;
        const own = coloured.map;
        if (!own || own === texture) continue;
        // The new picture is laid and read exactly as the one in the file.
        texture.flipY = own.flipY;
        texture.wrapS = own.wrapS;
        texture.wrapT = own.wrapT;
        texture.magFilter = own.magFilter;
        texture.minFilter = own.minFilter;
        texture.colorSpace = own.colorSpace;
        texture.channel = own.channel;
        coloured.map = texture;
        replaced.add(own);
      }
    });
    if (replaced.size === 0) texture.dispose();
    for (const own of replaced) own.dispose();
  }

  /** Put the pose on the figure. Takes effect at the next `update`. */
  applyPose(pose: Pose) {
    const vrm = this.vrm;
    if (!vrm) return;
    // What the pose leaves out goes back to rest: identity rotation, weight 0.
    for (const name of Object.keys(vrm.humanoid.humanBones)) {
      vrm.humanoid
        .getNormalizedBoneNode(name as VRMHumanBoneName)
        ?.quaternion.identity();
    }
    const driven = new Set<string>();
    for (const { bone, rotation } of pose.bones) {
      // A humanoid bone goes to its normalised node; any other name is an extra bone,
      // whose local rotation the core gives in full.
      const node = vrm.humanoid.getNormalizedBoneNode(bone as VRMHumanBoneName);
      if (node) node.quaternion.fromArray(rotation);
      else {
        const extra = this.namedNodes.get(bone);
        if (extra) {
          extra.quaternion.fromArray(rotation);
          driven.add(bone);
        }
      }
    }
    // An extra bone the pose leaves out goes back to its rest rotation.
    for (const name of this.drivenNames) {
      const rest = this.namedRest.get(name);
      if (!driven.has(name) && rest) {
        this.namedNodes.get(name)?.quaternion.fromArray(rest);
      }
    }
    this.drivenNames = driven;
    const hips = vrm.humanoid.getNormalizedBoneNode("hips");
    if (hips) hips.position.fromArray(pose.hips_position);
    const raised = Math.max(
      0,
      pose.hips_position[1] - this.restHipsPosition[1],
    );
    if (raised > 0 || this.raised > 0) {
      this.raised = raised;
      // The camera holds the highest point, so that it does not bob along; it
      // comes back as the figure lands.
      this.raisedMost = Math.max(
        raised,
        Math.min(this.raisedMost, raised / BOB_SHARE),
      );
      this.shadow.show(raised, this.restBottom);
      this.frame(this.camera.aspect);
    }
    const expressions = vrm.expressionManager;
    if (expressions) {
      const weights = new Map(pose.expressions.map((e) => [e.name, e.weight]));
      for (const expression of expressions.expressions) {
        expressions.setValue(
          expression.expressionName,
          weights.get(expression.expressionName) ?? 0,
        );
      }
    }
    if (vrm.lookAt) {
      if (pose.look_at) {
        vrm.lookAt.target = null;
        vrm.lookAt.lookAt(new Vector3().fromArray(pose.look_at));
      }
    }
  }

  /** Step the figure's springs and constraints, then draw. */
  update(dt: number) {
    const vrm = this.vrm;
    if (vrm) {
      vrm.humanoid.update();
      vrm.lookAt?.update(dt);
      vrm.expressionManager?.update();
      vrm.nodeConstraintManager?.update();
      this.springTime += Math.min(dt, MAX_FRAME_SECONDS);
      while (this.springTime >= SPRING_STEP_SECONDS) {
        vrm.springBoneManager?.update(SPRING_STEP_SECONDS);
        this.springTime -= SPRING_STEP_SECONDS;
      }
    }
    this.renderer.render(this.scene, this.camera);
  }

  /** Match the canvas to its size on the page and frame the figure again. */
  resize() {
    const width = Math.max(1, this.canvas.clientWidth);
    const height = Math.max(1, this.canvas.clientHeight);
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    this.renderer.setSize(width, height, false);
    this.frame(width / height);
  }

  dispose() {
    this.removeFigure();
    this.shadow.dispose();
    this.renderer.dispose();
  }

  /**
   * Narrow the bounds to the head: the vertices that follow the head bone more
   * than any other. Ears and antennae have bones of their own, so they are not
   * counted.
   */
  private boundFace(vrm: VRM) {
    const head = vrm.humanoid.getRawBoneNode("head");
    const face = new Box3();
    const vertex = new Vector3();
    vrm.scene.traverse((node) => {
      const mesh = node as SkinnedMesh;
      if (!mesh.isSkinnedMesh) return;
      const headIndex = mesh.skeleton.bones.findIndex((bone) => bone === head);
      const { skinIndex, skinWeight } = mesh.geometry.attributes;
      if (headIndex < 0 || !skinIndex || !skinWeight) return;
      for (let i = 0; i < skinIndex.count; i++) {
        let weight = 0;
        for (let slot = 0; slot < 4; slot++) {
          if (skinIndex.getComponent(i, slot) === headIndex)
            weight += skinWeight.getComponent(i, slot);
        }
        if (weight <= 0.5) continue;
        mesh.getVertexPosition(i, vertex);
        face.expandByPoint(mesh.localToWorld(vertex));
      }
    });
    if (!face.isEmpty()) this.bounds.copy(face);
  }

  /** Aim the camera so the bounds fit an area of this aspect. */
  private frame(aspect: number) {
    this.camera.aspect = aspect;
    if (!this.bounds.isEmpty()) {
      const size = this.bounds.getSize(new Vector3());
      const center = this.bounds.getCenter(new Vector3());
      const tan = Math.tan((FOV / 2) * (Math.PI / 180));
      if (this.framing === "face") {
        // The face stays in its circle, also when the figure flies.
        center.y += this.raised;
      } else {
        // The camera steps back as far as a flight would leave the picture, so
        // that no wing or feeler is cut off and the canvas keeps its size.
        const halfSeen = Math.max(size.y / 2, size.x / 2 / aspect) * 1.12;
        const over = size.y / 2 + this.raisedMost * 1.1 - halfSeen;
        if (over > 0) {
          size.y += 2 * over;
          center.y += over;
        }
      }
      const distance =
        Math.max(size.y / 2 / tan, size.x / 2 / (tan * aspect)) * 1.12 +
        size.z / 2;
      this.camera.near = Math.max(0.01, distance - size.z * 2);
      this.camera.far = distance + size.z * 4;
      this.camera.position.set(
        center.x,
        center.y + size.y * 0.02,
        center.z + distance,
      );
      this.camera.lookAt(center);
    }
    this.camera.updateProjectionMatrix();
  }

  private removeFigure() {
    if (!this.vrm) return;
    this.scene.remove(this.vrm.scene);
    VRMUtils.deepDispose(this.vrm.scene);
    this.vrm = null;
    this.namedNodes.clear();
    this.namedRest.clear();
    this.drivenNames = new Set();
    this.hiddenNames = [];
    this.raised = 0;
    this.raisedMost = 0;
    this.shadow.mesh.visible = false;
    this.bounds.makeEmpty();
  }
}
