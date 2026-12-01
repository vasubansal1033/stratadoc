; Surface query for Go.
;
; Each pattern selects one kind of top-level declaration. The capture name
; tells src/surface/go.rs which renderer to use. Visibility (exported or not)
; is decided in Rust, because Go encodes it in the first letter of the name,
; which is easier to test there than with a #match? predicate per pattern.

(source_file (function_declaration) @func)
(source_file (method_declaration) @method)
(source_file (type_declaration (type_spec) @type))
(source_file (type_declaration (type_alias) @alias))
(source_file (const_declaration (const_spec) @const))
(source_file (var_declaration (var_spec) @var))
(source_file (var_declaration (var_spec_list (var_spec) @var)))

; Imports can only appear at the top of a Go file, but matching them anywhere
; keeps the pattern short.
(import_spec path: (interpreted_string_literal (interpreted_string_literal_content) @import))
