//! The JNI entry points of `io.oviyan.Native`, over the C ABI.

use crate::capi;
use jni::JNIEnv;
use jni::objects::{JByteArray, JByteBuffer, JClass, JFloatArray};
use jni::sys::{jdouble, jfloat, jint, jlong};

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_oviyan_Native_create(_: JNIEnv, _: JClass) -> jlong {
    capi::oviyan_create() as jlong
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_oviyan_Native_destroy(_: JNIEnv, _: JClass, h: jlong) -> jint {
    capi::oviyan_destroy(h as u64) as jint
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_oviyan_Native_setOptions(
    env: JNIEnv,
    _: JClass,
    h: jlong,
    blob: JByteArray,
) -> jint {
    let Ok(blob) = env.convert_byte_array(&blob) else {
        return capi::BAD_ARGUMENT as jint;
    };
    // SAFETY: the pointer and length are the vector's
    unsafe { capi::oviyan_set_options(h as u64, blob.as_ptr(), blob.len()) as jint }
}

// ponytail: the values are copied out of Java and again by the C ABI; borrow the Java array
// instead if loading a large series shows up in a profile.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_oviyan_Native_addSeriesRegular(
    env: JNIEnv,
    _: JClass,
    h: jlong,
    x0: jdouble,
    dx: jdouble,
    y: JFloatArray,
) -> jint {
    let Ok(len) = env.get_array_length(&y) else {
        return capi::BAD_ARGUMENT as jint;
    };
    let mut values = Vec::new();
    if values.try_reserve_exact(len as usize).is_err() {
        return capi::OUT_OF_MEMORY as jint;
    }
    values.resize(len as usize, 0.0);
    if env.get_float_array_region(&y, 0, &mut values).is_err() {
        return capi::BAD_ARGUMENT as jint;
    }
    // SAFETY: the pointer and length are the vector's
    unsafe {
        capi::oviyan_add_series_regular(h as u64, x0, dx, values.as_ptr(), values.len()) as jint
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_oviyan_Native_setViewport(
    _: JNIEnv,
    _: JClass,
    h: jlong,
    min: jdouble,
    max: jdouble,
) -> jint {
    capi::oviyan_set_viewport(h as u64, min, max) as jint
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_oviyan_Native_build(
    _: JNIEnv,
    _: JClass,
    h: jlong,
    width: jfloat,
    height: jfloat,
    dpr: jfloat,
) -> jint {
    capi::oviyan_build(h as u64, width, height, dpr) as jint
}

/// The display list in the engine's own memory, or null. The caller reads it before its next call
/// on the chart.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_oviyan_Native_displayList<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    h: jlong,
) -> JByteBuffer<'a> {
    let mut len = 0;
    // SAFETY: `len` is writable
    let ptr = unsafe { capi::oviyan_display_list(h as u64, &mut len) };
    if ptr.is_null() {
        return JByteBuffer::default();
    }
    // SAFETY: the list is `len` bytes until the chart changes
    unsafe { env.new_direct_byte_buffer(ptr.cast_mut(), len) }.unwrap_or_default()
}
