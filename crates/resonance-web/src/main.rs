#[cfg(target_arch = "wasm32")]
fn main() {
    use leptos::prelude::*;
    mount_to_body(|| {
        view! {
            <main>
                <h1>"RESONANCE"</h1>
                <p>"Development preview · Rust/WASM foundation"</p>
            </main>
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {}
