//! Updates of OKey: is there something new, is it really from the makers of OKey, and putting
//! it in place so that a program that works is there at every moment.
//!
//! No network, no process, no `unsafe`: `okey-net.exe` connects, `desktop-shell` starts it with
//! a permit of `privacy-permissions` and hands over what arrived. Nothing that arrives is
//! trusted before its signature is checked.

#![forbid(unsafe_code)]

pub mod application;
pub mod domain;
pub mod infrastructure;
