import {
  CanvasTexture,
  Mesh,
  MeshBasicMaterial,
  PlaneGeometry,
  type Vector3,
} from "three";

/** The shadow is at its darkest from this height on, in metres. */
const FULL_AT_METRES = 0.08;
const DARKEST = 0.3;
const WIDTH_METRES = 0.42;
const DEPTH_METRES = 0.3;

/** A soft round patch, dark in the middle. */
function softPatch(): CanvasTexture {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 64;
  const paper = canvas.getContext("2d");
  if (paper) {
    const fade = paper.createRadialGradient(32, 32, 0, 32, 32, 32);
    fade.addColorStop(0, "rgba(0,0,0,1)");
    fade.addColorStop(0.5, "rgba(0,0,0,0.55)");
    fade.addColorStop(1, "rgba(0,0,0,0)");
    paper.fillStyle = fade;
    paper.fillRect(0, 0, 64, 64);
  }
  return new CanvasTexture(canvas);
}

/**
 * The shadow on the floor under a figure that flies. It shows only while the
 * figure is up, and becomes smaller the higher it is.
 */
export class FlightShadow {
  private readonly patch = softPatch();
  private readonly material = new MeshBasicMaterial({
    map: this.patch,
    transparent: true,
    depthWrite: false,
    opacity: 0,
  });
  readonly mesh = new Mesh(new PlaneGeometry(1, 1), this.material);

  constructor() {
    this.mesh.rotation.x = -Math.PI / 2;
    this.mesh.visible = false;
  }

  /** `raised` is how high the figure is, in metres; `floor` where its feet stand at rest. */
  show(raised: number, floor: Vector3) {
    this.mesh.visible = raised > 0.005;
    this.mesh.position.copy(floor);
    const size = 1 - Math.min(raised, 0.4);
    this.mesh.scale.set(WIDTH_METRES * size, DEPTH_METRES * size, 1);
    this.material.opacity = DARKEST * Math.min(1, raised / FULL_AT_METRES);
  }

  dispose() {
    this.mesh.geometry.dispose();
    this.material.dispose();
    this.patch.dispose();
  }
}
