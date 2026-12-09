# Engineering conventions

Build RESONANCE in verified checkpoints. Use Conventional Commits, push each
completed change, and preserve meaningful history. Use milestone pull requests
and merge commits after checks pass. Keep PROGRESS.md current and record
measured results and capability limits accurately.

Keep audio and rendering computation in Rust and WGSL. Use JavaScript for
browser interoperability. Run relevant formatting, Rust, WASM, shader, and
browser checks before committing. Keep code buildable at each checkpoint.
Keep user audio local, and exclude credentials and personal media from Git.
Document architectural decisions outside the implementation.
