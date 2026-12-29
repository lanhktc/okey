//! Settings files: readable TOML, always replaced as a whole, never overwritten when they
//! could not be understood.

pub mod codec;
pub mod crash_file;
pub mod data_folder;
pub mod file_ops;
pub mod file_store;
pub mod privacy_codec;
pub mod privacy_store;
