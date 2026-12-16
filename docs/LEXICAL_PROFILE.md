# Bounded lexical extraction profile v1

General ast:text is exact source spelling, with all default / original-CST leaves / none. These settings do not govern the following lexical facts.

| Language/construct | Observed node or field | Meaning/property | Extraction | Exclusions |
|---|---|---|---|---|
| TS/Go terminal field child | Any observed field whose declared property is owl:DatatypeProperty in retained ontology | Exact source lexeme on field owner, native lang:field-name (e.g. lang:name, lang:property) | Original child has zero children; slice exact original bytes; serializer escapes RDF terms | No arbitrary subtree conversion |
| TS atomic string in declared literal field | string child in name/key/module/etc. only where literal property is declared | Exact quoted source lexeme via declared field property | Recognize native atomic string kind even with delimiter/content children | No computed_property_name, template, concatenation, call, object or expression coercion |
| TS ordinary string | named string node, single or double quoted | Decoded Unicode string, exactly one rdf:value xsd:string on that node | ECMAScript ordinary escapes, hex, fixed/braced Unicode, paired UTF-16 surrogates, identity escapes, line continuations; direct UTF-8 scalars preserved | Legacy numeric/octal escapes, lone UTF-16 surrogates and invalid escapes get no value with unsupported coverage warning; no templates |
| Go interpreted string | interpreted_string_literal, including import_spec path | Decoded UTF-8 string, exactly one rdf:value xsd:string on existing node | Go simple escapes, 3-digit octal / 2-digit hex byte escapes; 4/8-digit Unicode scalar escapes; decode resulting bytes as UTF-8 | Non-UTF-8 byte results, invalid escapes or non-scalar Unicode get no value and warning |
| Go raw string | raw_string_literal | Decoded string, exactly one rdf:value xsd:string on existing node | Strip backtick delimiters, discard CR per Go language rule; preserve remaining bytes | No evaluation or interpolation |

Retain every declared object field to a retained named node independently of literal conveniences, including go:field_path -> string node -> rdf:value. Emit no object link to anonymous nodes. Repeated fields remain multiple graph values, never a map overwrite. Duplicate identical RDF triples do not establish occurrence counts.

rdf:value semantics are this profile's owner-approved decoded-value convention, not a claim about native upstream Repolex emission. Native lexical field conveniences stay source lexemes; they are not changed to decoded strings. Names without an observed declared name field are identified by their native kind and source anchors, not an invented predicate. Do not synthesize a name property on every identifier node.

Vocabulary evidence: captured TypeScript/Go ontology datatype-property comments say 'Literal value for ... field when it contains a terminal node'. Here atomic ordinary string tokens are bounded lexical terminals despite their internal CST delimiter/fragment children. Structural fields remain the owner-approved named-node reference projection. Parser acceptance is syntactic, not a TypeScript compiler/Go type-checking claim. Runtime/grammar language versions are the pinned distributions; decoder rules are the modern ordinary ECMAScript and Go literal forms stated above.

Consumer coverage: warning means unavailable decoded value, never empty string, replacement character, passing comparison or invented value. Consumers requiring these unsupported observations must reject incomplete coverage. Templates/computed expressions are excluded even when a constant could be guessed; no numeric, boolean, rune or constant-folding rdf:value in v1.
