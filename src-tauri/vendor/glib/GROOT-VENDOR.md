# GLib vendor record

This is the unmodified crates.io `glib` 0.18.5 distribution except for the exact
two-line `VariantStrIter::impl_get` fix from upstream gtk-rs-core commit
[`05dff0ee696f9bcd8617cd48c4b812d046d440cb`](https://github.com/gtk-rs/gtk-rs-core/commit/05dff0ee696f9bcd8617cd48c4b812d046d440cb)
(PR 1343): declare `p` mutable and pass `&mut p` to `g_variant_get_child`.
This closes RUSTSEC-2024-0429 without changing the GTK 0.18 API or dependency versions.

The original archive SHA-256 is
`233daaf6e83ae6a12a52055f568f9d7cf4671dabb78ff9560ab6da230ce00ee5`,
matching the previously locked crates.io package. Its recorded upstream source is
`42b9caf98e03ded086362d9653ca58fe94dc8658`. All original files, tests and MIT
license are retained. There is no package build script. The original manifest is
unchanged, including features and dependency constraints.

The optimized Linux regression links the exact patched crate emitted by Cargo
and covers both iterator directions, skipping, exhaustion, empty strings and UTF-8.
The scanner may still identify the original version; no advisory is ignored or
allowlisted. Remove the local patch when a compatible upstream dependency graph
provides the fix.
