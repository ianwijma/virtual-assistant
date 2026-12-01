import {
  Color,
  DirectionalLight,
  HemisphereLight,
  PerspectiveCamera,
  Scene,
} from "three";
import type { Figure } from "./figure";

const FOV = 28;

/**
 * The scene of one view: the figure, one light from above and in front and
 * an even fill (rendering.md; lower and cooler in dark), and a camera that
 * frames the whole figure. A figure can be in one stage at a time.
 */
export class FigureStage {
  readonly scene = new Scene();
  readonly camera = new PerspectiveCamera(FOV, 1, 0.01, 100);
  private readonly fill = new HemisphereLight(0xffffff, 0xd9dde6, 2.4);
  private readonly key = new DirectionalLight(0xffffff, 1.7);

  constructor(readonly figure: Figure) {
    this.key.position.set(0.6, 1.6, 2.2);
    this.scene.add(this.fill, this.key, this.figure.root);
  }

  setDark(dark: boolean) {
    this.fill.color = new Color(dark ? 0x9fb0d6 : 0xffffff);
    this.fill.groundColor = new Color(dark ? 0x5a6585 : 0xd9dde6);
    this.fill.intensity = dark ? 1.5 : 2.4;
    this.key.color = new Color(dark ? 0xc4d2ff : 0xffffff);
    this.key.intensity = dark ? 1.1 : 1.7;
  }

  /** Aim the camera so the whole figure fits an area of this aspect. */
  setAspect(aspect: number) {
    const size = this.figure.bounds.getSize(this.camera.position.clone());
    const c = this.figure.bounds.getCenter(this.camera.position.clone());
    const tan = Math.tan((FOV / 2) * (Math.PI / 180));
    const d =
      Math.max(size.y / 2 / tan, size.x / 2 / (tan * aspect)) * 1.12 +
      size.z / 2;
    this.camera.aspect = aspect;
    this.camera.near = Math.max(0.01, d - size.z * 2);
    this.camera.far = d + size.z * 4;
    this.camera.position.set(c.x, c.y + size.y * 0.02, c.z + d);
    this.camera.lookAt(c);
    this.camera.updateProjectionMatrix();
  }

  dispose() {
    this.scene.remove(this.figure.root);
  }
}
