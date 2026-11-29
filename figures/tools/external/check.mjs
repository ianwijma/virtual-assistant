// Outside checks of a built figure: the Khronos glTF Validator on the .vrm and
// every clip, then three.js with three-vrm and three-vrm-animation (under Node,
// no WebGL) loading the model and binding every clip to it.
//
//   node figures/tools/external/check.mjs <figure-out-dir> --json <path>
//
// Exit code: 0 all passed, 1 a check failed, 2 the tool itself failed.
// The JSON holds `pass`, `files` (per file: validator counts and messages,
// loaded, problems) and `checks` (a flat list: id, value, status).

import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import * as THREE from 'three';
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js';
import { VRMLoaderPlugin, VRMUtils } from '@pixiv/three-vrm';
import { VRMAnimationLoaderPlugin, VRMLookAtQuaternionProxy, createVRMAnimationClip } from '@pixiv/three-vrm-animation';

const require = createRequire(import.meta.url);
const validator = require('gltf-validator');

// Node has no browser: the loaders want `self` and an image decoder. Textures
// are not decoded, only counted, so a stub is enough.
globalThis.self = globalThis;
globalThis.createImageBitmap = async () => ({ width: 1, height: 1, close() {} });

const args = process.argv.slice(2);
const jsonAt = args.indexOf('--json');
const jsonPath = jsonAt >= 0 ? args[jsonAt + 1] : null;
const dir = args.find((a, i) => !a.startsWith('--') && i !== jsonAt + 1);
if (!dir || !fs.existsSync(dir)) {
  console.error('usage: node check.mjs <figure-out-dir> --json <path>');
  process.exit(2);
}

const toArrayBuffer = (buf) => buf.buffer.slice(buf.byteOffset, buf.byteOffset + buf.byteLength);

function makeLoader(plugin) {
  const loader = new GLTFLoader();
  loader.register((parser) => plugin(parser));
  return loader;
}

const parse = (loader, buf) => new Promise((res, rej) => loader.parse(toArrayBuffer(buf), '', res, rej));

async function validate(buf, name) {
  const report = await validator.validateBytes(new Uint8Array(buf), {
    uri: name,
    maxIssues: 200,
    externalResourceFunction: () => Promise.reject(new Error('no external resources')),
  });
  const { numErrors, numWarnings, numInfos, messages } = report.issues;
  return {
    errors: numErrors,
    warnings: numWarnings,
    infos: numInfos,
    messages: messages.filter((m) => m.severity <= 1).map((m) => `${m.code} ${m.pointer ?? ''} ${m.message}`),
  };
}

function worldPos(obj) {
  obj.updateWorldMatrix(true, false);
  return new THREE.Vector3().setFromMatrixPosition(obj.matrixWorld);
}

// Model: humanoid, expressions, look-at origin, springs and colliders.
function inspectModel(vrm, json, problems) {
  const info = {};
  const bones = Object.keys(vrm.humanoid?.humanBones ?? {});
  info.humanoid_bones = bones.length;
  if (bones.length < 15) problems.push(`only ${bones.length} humanoid bones`);
  info.expressions = Object.keys(vrm.expressionManager?.expressionMap ?? {}).length;
  if (!info.expressions) problems.push('no expressions');
  info.look_at = vrm.lookAt ? vrm.lookAt.applier?.constructor?.name ?? 'yes' : 'none';
  if (!vrm.lookAt) problems.push('no look-at');

  // Look-at origin against the eyes, where both eyes are bones.
  const head = vrm.humanoid.getRawBoneNode('head');
  const le = vrm.humanoid.getRawBoneNode('leftEye');
  const re = vrm.humanoid.getRawBoneNode('rightEye');
  vrm.scene.updateMatrixWorld(true);
  if (vrm.lookAt && head) {
    const origin = worldPos(head).add(vrm.lookAt.offsetFromHeadBone.clone());
    info.look_at_origin = origin.toArray().map((v) => +v.toFixed(4));
    if (le && re) {
      const mid = worldPos(le).add(worldPos(re)).multiplyScalar(0.5);
      const gap = origin.distanceTo(mid);
      info.look_at_to_eye_midpoint_m = +gap.toFixed(4);
      if (gap > 0.03) problems.push(`look-at origin ${gap.toFixed(3)} m from the eyes' midpoint`);
    } else {
      info.look_at_to_eye_midpoint_m = 'skipped: no eye bones';
    }
  }

  // Springs and colliders: the file's JSON against what three-vrm built.
  const sb = json.extensions?.VRMC_springBone;
  const m = vrm.springBoneManager;
  info.spring_chains_in_file = sb?.springs?.length ?? 0;
  info.colliders_in_file = sb?.colliders?.length ?? 0;
  info.spring_joints_read = m ? m.joints.size : 0;
  info.colliders_read = m ? m.colliders?.length ?? 0 : 0;
  if (sb && !m) problems.push('springBone in the file, but three-vrm read none');
  if (m && sb) {
    const expected = sb.springs.reduce((n, s) => n + s.joints.length - 1, 0) // the last joint of a chain only ends it;
    if (m.joints.size !== expected) problems.push(`spring joints read ${m.joints.size}, file has ${expected}`);
    if (info.colliders_read !== info.colliders_in_file) problems.push('colliders read differ from the file');
  }
  return info;
}

// Clip: bind it to the model, check every track has a target, play it.
function bindClip(vrma, vrm, problems) {
  const info = {};
  const clip = createVRMAnimationClip(vrma, vrm);
  info.duration_s = +clip.duration.toFixed(3);
  info.tracks = clip.tracks.length;
  if (!clip.tracks.length) problems.push('clip has no tracks');
  if (!(clip.duration >= 0)) problems.push('bad duration');
  let lost = 0;
  for (const t of clip.tracks) {
    const name = t.name.split('.')[0];
    const isExpr = name.startsWith('VRM') || vrm.expressionManager?.getExpression(name);
    if (!vrm.scene.getObjectByName(name) && !isExpr) lost++;
  }
  info.tracks_without_target = lost;
  if (lost) problems.push(`${lost} tracks have no target on the model`);
  const mixer = new THREE.AnimationMixer(vrm.scene);
  const action = mixer.clipAction(clip);
  action.play();
  for (const f of [0, 0.5, 1]) {
    mixer.setTime(clip.duration * f);
    vrm.update(1 / 30);
  }
  if (!vrm.scene.matrixWorld.elements.every(Number.isFinite)) problems.push('non-finite pose');
  let bad = 0;
  vrm.scene.traverse((o) => { if (!o.position.toArray().every(Number.isFinite)) bad++; });
  if (bad) problems.push(`${bad} nodes with non-finite positions`);
  return info;
}

async function main() {
  const files = {};
  const checks = [];
  const record = (id, value, ok) => checks.push({ id, value, status: ok ? 'pass' : 'fail' });
  const vrmFiles = fs.readdirSync(dir).filter((f) => f.endsWith('.vrm'));
  const clipDir = path.join(dir, 'clips');
  const clipFiles = fs.existsSync(clipDir) ? fs.readdirSync(clipDir).filter((f) => f.endsWith('.vrma')).sort() : [];
  if (!vrmFiles.length) throw new Error(`no .vrm in ${dir}`);

  let vrm = null;
  for (const f of vrmFiles) {
    const buf = fs.readFileSync(path.join(dir, f));
    const entry = { validator: await validate(buf, f), loaded: false, problems: [] };
    try {
      const json = JSON.parse(Buffer.from(buf.subarray(20, 20 + buf.readUInt32LE(12))).toString('utf8'));
      const gltf = await parse(makeLoader((p) => new VRMLoaderPlugin(p)), buf);
      vrm = gltf.userData.vrm;
      if (!vrm) throw new Error('no VRM in the file');
      VRMUtils.rotateVRM0(vrm);
      entry.loaded = true;
      if (vrm.lookAt) { // clips drive the gaze through this proxy
        const proxy = new VRMLookAtQuaternionProxy(vrm.lookAt);
        proxy.name = 'lookAtQuaternionProxy';
        vrm.scene.add(proxy);
      }
      entry.model = inspectModel(vrm, json, entry.problems);
    } catch (e) {
      entry.problems.push(`load failed: ${e.message ?? e}`);
    }
    files[f] = entry;
    record(`vrm-validator-errors:${f}`, entry.validator.errors, entry.validator.errors === 0);
    record(`vrm-validator-warnings:${f}`, entry.validator.warnings, entry.validator.warnings === 0);
    record(`vrm-loads:${f}`, entry.loaded, entry.loaded);
    record(`vrm-checks:${f}`, entry.problems.length, entry.problems.length === 0);
    if (!vrm) break;
  }

  for (const f of clipFiles) {
    const buf = fs.readFileSync(path.join(clipDir, f));
    const entry = { validator: await validate(buf, f), loaded: false, bound: false, problems: [] };
    try {
      const gltf = await parse(makeLoader((p) => new VRMAnimationLoaderPlugin(p)), buf);
      const vrma = gltf.userData.vrmAnimations?.[0];
      if (!vrma) throw new Error('no VRM animation in the file');
      entry.loaded = true;
      if (vrm) {
        entry.clip = bindClip(vrma, vrm, entry.problems);
        entry.bound = entry.problems.length === 0;
      } else {
        entry.problems.push('no model to bind to');
      }
    } catch (e) {
      entry.problems.push(`load failed: ${e.message ?? e}`);
    }
    files[`clips/${f}`] = entry;
  }
  const clipEntries = Object.entries(files).filter(([k]) => k.startsWith('clips/'));
  const sum = (key) => clipEntries.reduce((n, [, e]) => n + e.validator[key], 0);
  record('clips-found', clipEntries.length, clipEntries.length > 0);
  record('clips-validator-errors', sum('errors'), sum('errors') === 0);
  record('clips-validator-warnings', sum('warnings'), sum('warnings') === 0);
  record('clips-loaded', clipEntries.filter(([, e]) => e.loaded).length, clipEntries.every(([, e]) => e.loaded));
  record('clips-bound', clipEntries.filter(([, e]) => e.bound).length, clipEntries.every(([, e]) => e.bound));

  const pass = checks.every((c) => c.status === 'pass');
  return {
    tool: 'figures/tools/external/check.mjs',
    versions: { three: THREE.REVISION, 'gltf-validator': validator.version?.() ?? 'unknown' },
    dir: path.resolve(dir),
    pass,
    files,
    checks,
  };
}

try {
  const result = await main();
  if (jsonPath) {
    fs.mkdirSync(path.dirname(path.resolve(jsonPath)), { recursive: true });
    fs.writeFileSync(jsonPath, JSON.stringify(result, null, 2));
  }
  for (const c of result.checks.filter((c) => c.status !== 'pass')) console.log(`FAIL ${c.id}: ${c.value}`);
  for (const [f, e] of Object.entries(result.files))
    for (const p of [...e.problems, ...e.validator.messages]) console.log(`  ${f}: ${p}`);
  console.log(`${result.pass ? 'PASS' : 'FAIL'}: ${Object.keys(result.files).length} files, ${result.checks.length} checks`);
  process.exit(result.pass ? 0 : 1);
} catch (e) {
  console.error('tool error:', e.stack ?? e);
  process.exit(2);
}
