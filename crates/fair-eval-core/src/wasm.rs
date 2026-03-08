//! WASM-compatible send and sync bounds.
//!
//! The harness is CLI-first today, but the traits are written in a way that
//! does not preclude WebAssembly targets later.

use std::future::Future;
use std::pin::Pin;

/// Send-like bound that compiles on both native and WASM targets.
#[cfg(not(target_family = "wasm"))]
pub trait WasmCompatSend: Send {}

/// Send-like bound that compiles on both native and WASM targets.
#[cfg(target_family = "wasm")]
pub trait WasmCompatSend {}

/// Sync-like bound that compiles on both native and WASM targets.
#[cfg(not(target_family = "wasm"))]
pub trait WasmCompatSync: Sync {}

/// Sync-like bound that compiles on both native and WASM targets.
#[cfg(target_family = "wasm")]
pub trait WasmCompatSync {}

#[cfg(not(target_family = "wasm"))]
impl<T> WasmCompatSend for T where T: Send {}

#[cfg(target_family = "wasm")]
impl<T> WasmCompatSend for T {}

#[cfg(not(target_family = "wasm"))]
impl<T> WasmCompatSync for T where T: Sync {}

#[cfg(target_family = "wasm")]
impl<T> WasmCompatSync for T {}

/// Boxed future alias that keeps the trait surface WASM-safe.
#[cfg(not(target_family = "wasm"))]
pub type WasmBoxedFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Boxed future alias that keeps the trait surface WASM-safe.
#[cfg(target_family = "wasm")]
pub type WasmBoxedFuture<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;
