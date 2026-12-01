; Surface query for Rust.
;
; Only items directly under the file are selected here. Items inside an inline
; `mod { ... }`, the members of an `impl` or a `trait`, and the fields and
; variants of a type are read in src/surface/rust.rs, because whether they are
; public depends on the item that contains them.

(source_file [
  (function_item)
  (struct_item)
  (enum_item)
  (trait_item)
  (impl_item)
  (const_item)
  (static_item)
  (type_item)
  (mod_item)
] @item)

; Imports are matched at any depth: a `use` inside a function body is still a
; dependency of the layer. The path is kept as written.
(use_declaration argument: (_) @use)
