# AMD SMI RAS decoder

These C sources and headers come from the `ras-decode` directories of
[AMD SMI 26.2.2](https://github.com/ROCm/amdsmi/tree/1e91f3c1527617066f50c22f9ec4368fe82e1a3c)
(ROCm 7.2.4). They retain AMD's MIT notices. ZLOCm builds the files that
`decode_afid` needs and supplies validated, aligned register arrays from its CPER parser.
