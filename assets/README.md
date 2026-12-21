# Assets

Third-party files bundled with Astra's tests, benchmarks and showcase. Every file here
records where it came from and under which licence. None of it comes from Hesiod or its
libraries; see the `astra-clean-room` skill.

## Fonts

| File | Source | Version | Licence | SHA-256 |
|---|---|---|---|---|
| `fonts/NotoSans-Regular.ttf` | [notofonts/latin-greek-cyrillic](https://github.com/notofonts/latin-greek-cyrillic), release `NotoSans-v2.015`, `NotoSans/hinted/ttf/` | 2.015 | SIL Open Font License 1.1 ([`fonts/OFL-NotoSans.txt`](fonts/OFL-NotoSans.txt)) | `478c558ea716033cd60c03438f628dfa75694dcf6b5f6d505a2f05fd2b4f3823` |
| `fonts/NotoSans-Bold.ttf` | as above | 2.015 | as above | `1df075a380fc7cb898acf64c1f7b3b4dd780de3caa860178bf929de35817a913` |
| `fonts/GoogleSansFlex.ttf` | [Google Fonts](https://github.com/google/fonts/tree/main/ofl/googlesansflex), variable font | 5.000 | SIL Open Font License 1.1 ([`fonts/OFL-GoogleSansFlex.txt`](fonts/OFL-GoogleSansFlex.txt)) | `a9ac770798857d5e8ac593ced42b22e40a7c08cec98319f92b0eccc2783a77ba` |
| `fonts/InterVariable.ttf` | [rsms/inter](https://github.com/rsms/inter), release `v4.001`, variable font | 4.001 | SIL Open Font License 1.1 ([`fonts/OFL-Inter.txt`](fonts/OFL-Inter.txt)) | `4989b125924991b90d05b2d16e0e388c48f7d5bb8b30539bbf9c755278d0ccaf` |

Astra Terrain uses Inter for all of its interface, as its design specifies.

The chat demo registers Google Sans Flex for its interface and keeps system fonts available for fallback.

Noto Sans is bundled because it is taken for the interface font of the Hesiod reference captures
(inferred from glyph shapes and measured widths; see `docs/hesiod-gui-reference.md`), and
because tests and reference renders must not depend on the fonts installed on a machine.
The hinted builds are used because the reference was rendered with hinting.

The OFL allows bundling and redistribution with software. The fonts stay under the OFL;
they are not covered by Astra's MIT/Apache-2.0 licence.
