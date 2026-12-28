# Menu faces

DejaVuSansUI-Regular.ttf and DejaVuSansUI-Bold.ttf are subsets of DejaVu
Sans 2.37 for the English and Russian controls. They keep the original
outlines and hinting. Include the [DejaVu copyright and license
notices](../../../tests/fixtures/DejaVu-LICENSE.txt) with distributions.
Bitstream Vera glyphs are copyright © 2003 Bitstream, Inc. DejaVu
changes are in the public domain.

HarfBuzz 14.1.0 generated the subsets using the default subset flags,
face 0, and the following Unicode selection.

    0020-017F,0300-052F,2000-206F,20A0-20BF,2100-214F,2190-2199,25A0-25FF
    2212,232B,2713,2605,2606,2715,2600,26A1,2630,1F5C0,FFFD

The source files have the following SHA-256 checksums.

    58568c88a01b80dfc056daca3eeafd434a0380df1a48dda53f0de0d716109bbd  DejaVuSans.ttf
    5c1247acef7f2b8522a31742c76d6adcb5569bacc0be7ceaa4dc39dd252ce895  DejaVuSans-Bold.ttf

Menu labels that need other characters use the reading font and its
configured fallback faces. Switching the reading font does not change
menu text covered by these two subsets.
