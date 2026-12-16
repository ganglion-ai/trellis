# Executed decoder support matrix

All named cases below execute the real CLI and independent RDFLib checks in all/leaves/none via tests/decoder_matrix.py. Supported cases assert exact xsd:string/cardinality, source spelling when enabled, source links and invariant nontext graphs. Unsupported cases assert no invented rdf:value and a warning.

| Case | Language | Coverage |
|---|---|---|
| ts-empty-single | typescript | Supported exact decoded value |
| ts-empty-double | typescript | Supported exact decoded value |
| ts-simple | typescript | Supported exact decoded value |
| ts-identity | typescript | Supported exact decoded value |
| ts-hex-latin1 | typescript | Supported exact decoded value |
| ts-fixed-unicode | typescript | Supported exact decoded value |
| ts-braced | typescript | Supported exact decoded value |
| ts-braced-leading-zeros | typescript | Supported exact decoded value |
| ts-raw-separators | typescript | Supported exact decoded value |
| ts-raw-unicode | typescript | Supported exact decoded value |
| ts-continue-lf | typescript | Supported exact decoded value |
| ts-continue-crlf | typescript | Supported exact decoded value |
| ts-continue-cr | typescript | Supported exact decoded value |
| ts-continue-ls | typescript | Supported exact decoded value |
| ts-continue-ps | typescript | Supported exact decoded value |
| ts-high-surrogate | typescript | Unsupported/unrepresentable; omit value with warning |
| ts-low-surrogate | typescript | Unsupported/unrepresentable; omit value with warning |
| ts-octal | typescript | Unsupported/unrepresentable; omit value with warning |
| ts-numeric-8 | typescript | Unsupported/unrepresentable; omit value with warning |
| ts-null-digit | typescript | Unsupported/unrepresentable; omit value with warning |
| go-empty | go | Supported exact decoded value |
| go-simple | go | Supported exact decoded value |
| go-byte-octal | go | Supported exact decoded value |
| go-byte-hex-utf8 | go | Supported exact decoded value |
| go-unicode | go | Supported exact decoded value |
| go-raw-empty | go | Supported exact decoded value |
| go-raw-cr | go | Supported exact decoded value |
| go-interpreted-cr | go | Supported exact decoded value |
| go-nonutf8-hex | go | Unsupported/unrepresentable; omit value with warning |
| go-nonutf8-octal | go | Unsupported/unrepresentable; omit value with warning |
| go-octal-overflow | go | Unsupported/unrepresentable; omit value with warning |
| go-surrogate | go | Unsupported/unrepresentable; omit value with warning |
| go-out-of-range | go | Unsupported/unrepresentable; omit value with warning |
| go-illegal-quote | go | Unsupported/unrepresentable; omit value with warning |

Additional loops verify non-interpolated/interpolated template exclusions and concatenation/variable expressions. Literal children keep their own decoded values; composite nodes receive no invented final value. Numeric/boolean/rune evaluation and constant folding remain excluded.

Parser errors and unsupported decoding are different outcomes. This bounded profile does not claim a language compiler or evaluation engine. The Go illegal escaped apostrophe is deliberately not decoded, even though the pinned syntax grammar accepts it. Modern ECMAScript raw U+2028/U+2029 are supported.

Observed RED/GREEN fix: TypeScript braced Unicode escapes with arbitrary leading zero padding were incorrectly excluded by a six-digit source-length cap. Numeric accumulation now bounds the resulting value instead; ts-braced-leading-zeros passes without normalization or replacement.
