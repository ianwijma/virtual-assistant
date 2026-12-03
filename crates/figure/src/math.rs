//! The small amount of vector, quaternion and matrix maths the figure needs.
//!
//! Quaternions are `[x, y, z, w]`. Matrices are 4x4, column-major, as glTF writes them.

/// A quaternion `[x, y, z, w]`.
pub type Quat = [f64; 4];

/// A 4x4 matrix, column-major.
pub type Mat4 = [f64; 16];

/// The quaternion that does not turn.
pub const QUAT_IDENTITY: Quat = [0.0, 0.0, 0.0, 1.0];

/// The matrix that does not move anything.
pub const MAT4_IDENTITY: Mat4 = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

/// `a * b`: turn by `b` first, then by `a`.
pub fn quat_multiply(a: Quat, b: Quat) -> Quat {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        ax * bw + aw * bx + ay * bz - az * by,
        ay * bw + aw * by + az * bx - ax * bz,
        az * bw + aw * bz + ax * by - ay * bx,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// The inverse of a unit quaternion.
pub fn quat_invert(q: Quat) -> Quat {
    [-q[0], -q[1], -q[2], q[3]]
}

/// Scales a quaternion to length one.
pub fn quat_normalize(q: Quat) -> Quat {
    let length = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if length < 1e-12 {
        QUAT_IDENTITY
    } else {
        [q[0] / length, q[1] / length, q[2] / length, q[3] / length]
    }
}

/// Spherical interpolation along the shortest path.
pub fn quat_slerp(from: Quat, to: Quat, amount: f64) -> Quat {
    let mut dot = from[0] * to[0] + from[1] * to[1] + from[2] * to[2] + from[3] * to[3];
    let mut target = to;
    if dot < 0.0 {
        dot = -dot;
        target = [-to[0], -to[1], -to[2], -to[3]];
    }
    let (from_weight, to_weight) = if dot > 0.9995 {
        // Nearly the same direction: a straight blend is accurate and avoids dividing by zero.
        (1.0 - amount, amount)
    } else {
        let angle = dot.clamp(-1.0, 1.0).acos();
        let sine = angle.sin();
        (
            ((1.0 - amount) * angle).sin() / sine,
            (amount * angle).sin() / sine,
        )
    };
    quat_normalize([
        from[0] * from_weight + target[0] * to_weight,
        from[1] * from_weight + target[1] * to_weight,
        from[2] * from_weight + target[2] * to_weight,
        from[3] * from_weight + target[3] * to_weight,
    ])
}

/// Linear interpolation of a vector.
pub fn vec3_lerp(from: [f64; 3], to: [f64; 3], amount: f64) -> [f64; 3] {
    [
        from[0] + (to[0] - from[0]) * amount,
        from[1] + (to[1] - from[1]) * amount,
        from[2] + (to[2] - from[2]) * amount,
    ]
}

/// `a * b`.
pub fn mat4_multiply(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut result = [0.0; 16];
    for column in 0..4 {
        for row in 0..4 {
            let mut sum = 0.0;
            for k in 0..4 {
                sum += a[k * 4 + row] * b[column * 4 + k];
            }
            result[column * 4 + row] = sum;
        }
    }
    result
}

/// Translation, rotation and scale as one matrix: `T * R * S`.
pub fn mat4_compose(translation: [f64; 3], rotation: Quat, scale: [f64; 3]) -> Mat4 {
    let [x, y, z, w] = rotation;
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, xy, xz) = (x * x2, x * y2, x * z2);
    let (yy, yz, zz) = (y * y2, y * z2, z * z2);
    let (wx, wy, wz) = (w * x2, w * y2, w * z2);
    [
        (1.0 - (yy + zz)) * scale[0],
        (xy + wz) * scale[0],
        (xz - wy) * scale[0],
        0.0,
        (xy - wz) * scale[1],
        (1.0 - (xx + zz)) * scale[1],
        (yz + wx) * scale[1],
        0.0,
        (xz + wy) * scale[2],
        (yz - wx) * scale[2],
        (1.0 - (xx + yy)) * scale[2],
        0.0,
        translation[0],
        translation[1],
        translation[2],
        1.0,
    ]
}

/// The translation part of a matrix.
pub fn mat4_translation(matrix: &Mat4) -> [f64; 3] {
    [matrix[12], matrix[13], matrix[14]]
}

/// The rotation of a matrix, with its scale taken out (as three.js `Matrix4.decompose` does).
pub fn mat4_rotation(matrix: &Mat4) -> Quat {
    let length = |offset: usize| {
        (matrix[offset] * matrix[offset]
            + matrix[offset + 1] * matrix[offset + 1]
            + matrix[offset + 2] * matrix[offset + 2])
            .sqrt()
    };
    let (mut scale_x, scale_y, scale_z) = (length(0), length(4), length(8));
    let determinant = matrix[0] * (matrix[5] * matrix[10] - matrix[9] * matrix[6])
        - matrix[4] * (matrix[1] * matrix[10] - matrix[9] * matrix[2])
        + matrix[8] * (matrix[1] * matrix[6] - matrix[5] * matrix[2]);
    if determinant < 0.0 {
        scale_x = -scale_x;
    }
    let safe = |value: f64| if value.abs() < 1e-12 { 1.0 } else { value };
    let (inverse_x, inverse_y, inverse_z) = (
        1.0 / safe(scale_x),
        1.0 / safe(scale_y),
        1.0 / safe(scale_z),
    );
    let m11 = matrix[0] * inverse_x;
    let m21 = matrix[1] * inverse_x;
    let m31 = matrix[2] * inverse_x;
    let m12 = matrix[4] * inverse_y;
    let m22 = matrix[5] * inverse_y;
    let m32 = matrix[6] * inverse_y;
    let m13 = matrix[8] * inverse_z;
    let m23 = matrix[9] * inverse_z;
    let m33 = matrix[10] * inverse_z;
    let trace = m11 + m22 + m33;
    // three.js `Quaternion.setFromRotationMatrix`.
    if trace > 0.0 {
        let s = 0.5 / (trace + 1.0).sqrt();
        [(m32 - m23) * s, (m13 - m31) * s, (m21 - m12) * s, 0.25 / s]
    } else if m11 > m22 && m11 > m33 {
        let s = 2.0 * (1.0 + m11 - m22 - m33).sqrt();
        [0.25 * s, (m12 + m21) / s, (m13 + m31) / s, (m32 - m23) / s]
    } else if m22 > m33 {
        let s = 2.0 * (1.0 + m22 - m11 - m33).sqrt();
        [(m12 + m21) / s, 0.25 * s, (m23 + m32) / s, (m13 - m31) / s]
    } else {
        let s = 2.0 * (1.0 + m33 - m11 - m22).sqrt();
        [(m13 + m31) / s, (m23 + m32) / s, 0.25 * s, (m21 - m12) / s]
    }
}

/// Moves a point by a matrix.
pub fn mat4_transform_point(matrix: &Mat4, point: [f64; 3]) -> [f64; 3] {
    let [x, y, z] = point;
    [
        matrix[0] * x + matrix[4] * y + matrix[8] * z + matrix[12],
        matrix[1] * x + matrix[5] * y + matrix[9] * z + matrix[13],
        matrix[2] * x + matrix[6] * y + matrix[10] * z + matrix[14],
    ]
}
