; Surface query for Python.
;
; Only module-level definitions are selected here. Methods are read from each
; class body in src/surface/python.rs, because whether a method is public
; depends on its class being public.

(module (function_definition) @func)
(module (decorated_definition definition: (function_definition)) @func)
(module (class_definition) @class)
(module (decorated_definition definition: (class_definition)) @class)
(module (expression_statement (assignment left: (identifier))) @assign)

; Imports are matched at any depth: an import inside a function body is still
; a dependency of the layer.
(import_statement) @import
(import_from_statement) @import_from
