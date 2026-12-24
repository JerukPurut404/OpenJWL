// Light defaults for JWPUB utility classes. Each row runs from 50 through 900.
pub(super) fn rgb(token: &str) -> Option<u32> {
    if let Some((family, shade)) = token.rsplit_once('-') {
        let index = match shade {
            "50" => 0,
            "100" => 1,
            "200" => 2,
            "300" => 3,
            "400" => 4,
            "500" => 5,
            "600" => 6,
            "700" => 7,
            "800" => 8,
            "900" => 9,
            _ => return None,
        };
        let row: &[u32; 10] = match family {
            "gray" => &[
                0xf1f1f1, 0xd8d8d8, 0xc0c0c0, 0xa7a7a7, 0x8e8e8e, 0x757575, 0x626262, 0x4f4f4f,
                0x3c3c3c, 0x292929,
            ],
            "coolGray" => &[
                0xedf2f3, 0xcddbdc, 0xafc2c5, 0x91a9ac, 0x748f92, 0x597477, 0x476467, 0x375255,
                0x284043, 0x1a2d2f,
            ],
            "warmGray" => &[
                0xf0eeea, 0xd5d0c6, 0xb9b2a2, 0x9c9380, 0x7e745f, 0x5e543f, 0x524832, 0x453b25,
                0x362d1a, 0x261f11,
            ],
            "blue" => &[
                0xe8effb, 0xc2d4f1, 0x9fb9e3, 0x7f9fd3, 0x6385bf, 0x4a6da7, 0x345996, 0x224680,
                0x143368, 0x0a224b,
            ],
            "cyan" => &[
                0xe6f7ff, 0xbce8ff, 0x98d8ff, 0x78c6fc, 0x5fb4ef, 0x4aa1dd, 0x2f8ac9, 0x1971ac,
                0x0a5883, 0x003d59,
            ],
            "teal" => &[
                0xeaf7f9, 0xc6e6ec, 0xa5d4dc, 0x86bfca, 0x6aa9b5, 0x51919d, 0x3c7f8b, 0x2a6b77,
                0x1b545f, 0x0f3c44,
            ],
            "turquoise" => &[
                0xe6fbfd, 0xbaf1f6, 0x92e3eb, 0x70d2db, 0x51bdc7, 0x37a5af, 0x22959f, 0x11808a,
                0x056871, 0x004b52,
            ],
            "mint" => &[
                0xe6f9f6, 0xb8ece4, 0x8adace, 0x5cc3b5, 0x34a999, 0x138a7a, 0x04806f, 0x007161,
                0x005e4f, 0x00453a,
            ],
            "jade" => &[
                0xe6fdef, 0xb8f6d3, 0x8cebb7, 0x67da9c, 0x47c681, 0x2bac66, 0x179e54, 0x1d8642,
                0x007132, 0x005322,
            ],
            "green" => &[
                0xeffbe6, 0xd3f2b9, 0xb7e492, 0x9cd36e, 0x81bd4f, 0x66a333, 0x54941f, 0x438110,
                0x326905, 0x224d00,
            ],
            "lime" => &[
                0xfcffe6, 0xf3ffb8, 0xe5fa8a, 0xd2eb5c, 0xbbd72e, 0x9fbb00, 0x93b000, 0x6c8500,
                0x597200, 0x4f5900,
            ],
            "sage" => &[
                0xeff8f2, 0xd4eada, 0xbadac3, 0xa2c9ac, 0x8bb697, 0x76a282, 0x5e8c6b, 0x487554,
                0x345c3f, 0x22402a,
            ],
            "brown" => &[
                0xf4efe8, 0xdfd2c1, 0xc8b59c, 0xae9879, 0x937a59, 0x755c3a, 0x684e2a, 0x59401d,
                0x473112, 0x33220a,
            ],
            "yellow" => &[
                0xfffce6, 0xfffba3, 0xfff37a, 0xffe852, 0xfad929, 0xe9c600, 0xcca500, 0x897215,
                0x665300, 0x4d3d00,
            ],
            "amber" => &[
                0xfff4e6, 0xffdfb8, 0xf8c98b, 0xecb368, 0xdb9c49, 0xc48430, 0xb47119, 0x9d5d07,
                0x814800, 0x593200,
            ],
            "gold" => &[
                0xfffae6, 0xffeeb8, 0xffdf8a, 0xffcd5c, 0xffb92e, 0xf1a100, 0xd68f00, 0x9b6d17,
                0x836200, 0x594700,
            ],
            "orange" => &[
                0xfff0e6, 0xffd4b8, 0xffba8a, 0xffa05c, 0xff862e, 0xe96d00, 0xd65a00, 0xac4700,
                0x833500, 0x592400,
            ],
            "coral" => &[
                0xffede6, 0xfdcfb9, 0xf6b293, 0xea9771, 0xd97e54, 0xc3673c, 0xb15124, 0x9a3d12,
                0x7e2b05, 0x591c00,
            ],
            "red" => &[
                0xffe7e6, 0xffbfb8, 0xff9b8a, 0xf57b62, 0xe55e44, 0xcf462b, 0xbf2f13, 0xa71d01,
                0x830f00, 0x590500,
            ],
            "maroon" => &[
                0xfbe7e6, 0xf1bdbc, 0xe49896, 0xd27674, 0xbd5856, 0xa43d3b, 0x942926, 0x801816,
                0x680c0a, 0x4c0402,
            ],
            "pink" => &[
                0xffe6f0, 0xfdbdd6, 0xf698bc, 0xeb78a4, 0xdb5d8d, 0xc64677, 0xb32d61, 0x9b1a4b,
                0x7e0b37, 0x590224,
            ],
            "purple" => &[
                0xf7edf4, 0xe6cde0, 0xd4aecb, 0xc192b6, 0xac769f, 0x965c88, 0x824676, 0x67305d,
                0x522149, 0x3a1433,
            ],
            "violet" => &[
                0xf1eafa, 0xd9c7ef, 0xc1a7e2, 0xaa89d1, 0x926fbd, 0x7b57a7, 0x664194, 0x522d7e,
                0x3e1d65, 0x2a1048,
            ],
            "indigo" => &[
                0xecebf4, 0xc9c8e0, 0xa9a7c9, 0x8a87b1, 0x6c6997, 0x504d7c, 0x3f3c6d, 0x2f2c5c,
                0x211e49, 0x151334,
            ],
            _ => return None,
        };
        return Some(row[index]);
    }
    Some(match token {
        "bgSecondary" => 0xf1f1f1,
        "borderDefault" => 0xa7a7a7,
        "black" => 0x121212,
        "white" => 0xffffff,
        "jworgBlue" => 0x4a6da7,
        "jwLibraryPurple" => 0x5b3c88,
        "jwLibraryOrange" => 0xe48515,
        "jwLanguageGreen" => 0x28b04b,
        "wolBlue" => 0x799fcc,
        "wtLibraryMaroon" => 0x723535,
        "jwStreamTeal" => 0x3599a7,
        "jwAppsOrange" => 0xe36600,
        "jwDocsMaroon" => 0xa43d3b,
        "textDefault" => 0x292929,
        "textSubdued" => 0x626262,
        _ => return None,
    })
}
