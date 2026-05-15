use jni::JNIEnv;
use jni::objects::{JClass, JString};
use jni::sys::jstring;

pub mod otp;
pub mod service;

#[no_mangle]
pub extern "system" fn Java_io_nio_app_NioCore_startRelay(
    mut env: JNIEnv,
    _class: JClass,
    storage_path: JString,
) {
    let storage_path: String = env
        .get_string(&storage_path)
        .expect("Couldn't get java string!")
        .into();
    match service::start_relay_hub(storage_path) {
        Ok(_)  => println!("NioCore: Relay started"),
        Err(e) => eprintln!("NioCore: Failed to start relay: {}", e),
    }
}

#[no_mangle]
pub extern "system" fn Java_io_nio_app_NioCore_stopRelay(
    _env: JNIEnv,
    _class: JClass,
) {
    match service::stop_relay_hub() {
        Ok(_)  => println!("NioCore: Relay stopped"),
        Err(e) => eprintln!("NioCore: Failed to stop relay: {}", e),
    }
}

#[no_mangle]
pub extern "system" fn Java_io_nio_app_NioCore_getOtp(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let otp = otp::generate_otp();
    env.new_string(otp).expect("Couldn't create java string!").into_raw()
}
