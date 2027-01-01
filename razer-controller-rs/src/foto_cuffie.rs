//! Foto ufficiali delle cuffie, controllate una per una: il modello si riconosce
//! dal codice USB. Chi non è in elenco tiene l'icona.

/// Vendor id, product id, nome del modello e foto sul sito del produttore.
type Voce = (u16, &'static [u16], &'static str, &'static str);

#[rustfmt::skip]
const FOTO: &[Voce] = &[
    (0x046d, &[0x0af7], "G PRO X 2 LIGHTSPEED",
        "https://resource.logitechg.com/w_1200,c_limit,q_auto,f_png/d_transparent.gif/content/dam/gaming/en/products/pro-x-2-lightspeed/gallery/gallery-1-pro-x-2-lightspeed-gaming-headset-black.png"),
    (0x046d, &[0x0b45], "G PRO X 3 LIGHTSPEED",
        "https://resource.logitechg.com/w_1200,c_limit,q_auto,f_png/d_transparent.gif/content/dam/gaming/en/products/pro-x3-lightspeed-pdp/gallery/pro-x3-lightspeed-headset-3qtr-front-left-angle-black-gallery-1.png"),
    (0x046d, &[0x0b18], "G522 LIGHTSPEED",
        "https://resource.logitechg.com/w_1200,c_limit,q_auto,f_png/d_transparent.gif/content/dam/gaming/en/products/g522-lightspeed-pdp/gallery-images/g522-midnight-black-3qtr-front-left-gallery-1.png"),
    (0x046d, &[0x0b21], "G325 LIGHTSPEED",
        "https://resource.logitechg.com/w_1200,c_limit,q_auto,f_png/d_transparent.gif/content/dam/gaming/en/products/g325-pdp/gallery/g325-lightspeed-3qtr-front-left-angle-black-gallery-1.png"),
    (0x046d, &[0x0a9c], "G432",
        "https://resource.logitechg.com/w_1200,c_limit,q_auto,f_png/d_transparent.gif/content/dam/gaming/en/products/g432/2025/g432-3qtr-front-left-angle-gallery-1.png"),
    (0x046d, &[0x0ac4], "G535",
        "https://resource.logitechg.com/w_1200,c_limit,q_auto,f_png/d_transparent.gif/content/dam/gaming/en/products/g535-wireless/g535-wireless-gallery-1.png"),
    (0x046d, &[0x0ab5, 0x0afe, 0x0b1f], "G733",
        "https://resource.logitechg.com/w_1200,c_limit,q_auto,f_png/d_transparent.gif/content/dam/gaming/en/products/g733/gallery/g733-black-gallery-1.png"),
    (0x046d, &[0x0a87], "G935",
        "https://resource.logitechg.com/w_1200,c_limit,q_auto,f_png/d_transparent.gif/content/dam/gaming/en/products/g935/2025/g935-3qtr-back-right-angle-gallery-1.png"),
    (0x046d, &[0x0aaa], "G PRO X",
        "https://resource.logitechg.com/w_1200,c_limit,q_auto,f_png/d_transparent.gif/content/dam/gaming/en/products/pro-x/pro-headset-gallery-1.png"),
    (0x046d, &[0x0aba], "G PRO X WIRELESS",
        "https://resource.logitechg.com/w_1200,c_limit,q_auto,f_png/d_transparent.gif/content/dam/gaming/en/products/pro-wireless/pro-wireless-headset-gallery-1.png"),
    (0x046d, &[0x0b1c], "ASTRO A50 GEN 5",
        "https://resource.logitechg.com/w_1200,c_limit,q_auto,f_png/d_transparent.gif/content/dam/gaming/en/products/a50-gen-5/astro-a50-x-gen-5-black-gallery-1.png"),
    (0x046d, &[0x0b2e, 0x0b35], "ASTRO A20 X",
        "https://resource.logitechg.com/w_1200,c_limit,q_auto,f_png/d_transparent.gif/content/dam/gaming/en/products/a20-x-pdp/gallery/a20x-3qtr-front-left-angle-black-gallery-4-new.png"),
    (0x1038, &[0x12ec], "ARCTIS NOVA 3",
        "https://images.ctfassets.net/hmm5mo4qf4mf/5U8AqVe9INM0OllGiniEmb/1c7103d5f7c01c5e2b6c3d72bb60d72b/arctis_nova_3_black_pdp_img_buy_06.png__1920x1080_crop-fit_optimize_subsampling-2-153.png?w=1200&fm=png"),
    (0x1038, &[0x2269, 0x226d], "ARCTIS NOVA 3P",
        "https://images.ctfassets.net/hmm5mo4qf4mf/6iXmUiisozVNZx3FGKd6jt/cac81a94df79f165d90cff1b3870ca72/arctis_nova_3p_wl_black_pdp_img_buy_01.png?w=1200&fm=png"),
    (0x1038, &[0x2232], "ARCTIS NOVA 5",
        "https://images.ctfassets.net/hmm5mo4qf4mf/1QvDl3k2WXksMdQxY3wONL/2b72d9750e5ee39d686b7beb2e5a5e6a/arctis_nova_5_wl_pdp_img_buy_03.png__1920x1080_crop-fit_optimize_subsampling-2-3255.png?w=1200&fm=png"),
    (0x1038, &[0x2253], "ARCTIS NOVA 5X",
        "https://images.ctfassets.net/hmm5mo4qf4mf/7tqkokzLssRsufDQjvV90q/0af98acfdcae73d36f8955ded28fd955/arctis_nova_5x_wl_pdp_img_buy_03.png__1920x1080_crop-fit_optimize_subsampling-2-3249.png?w=1200&fm=png"),
    (0x1038, &[0x2202, 0x2206, 0x223a, 0x227a, 0x22a4, 0x22a1, 0x2258, 0x229e, 0x22ad, 0x22a9, 0x22a5, 0x227e], "ARCTIS NOVA 7",
        "https://images.ctfassets.net/hmm5mo4qf4mf/3amFutEPE0c8ogqBydJh0j/c8498e03f4aec03528328c08c2768670/arctis_nova_7_black_pdp_img_buy_06.png__1920x1080_crop-fit_optimize_subsampling-2-182.png?w=1200&fm=png"),
    (0x1038, &[0x220a, 0x22a7, 0x2298], "ARCTIS NOVA 7P",
        "https://images.ctfassets.net/hmm5mo4qf4mf/RlX2za50hkWyJybs3XoIO/27c1fc9d78ac34ea11acb647d5ebac11/arctis_nova_7p_black_pdp_img_buy_06.png__1920x1080_crop-fit_optimize_subsampling-2-195.png?w=1200&fm=png"),
    (0x1038, &[0x12e0, 0x12e5], "ARCTIS NOVA PRO WIRELESS",
        "https://images.ctfassets.net/hmm5mo4qf4mf/26Exn6YSwJ5dG8nyVxbDx1/ee31e09c726a07457737dacc62a95043/arctis_nova_pro_wl_black_img_buy_2_2.png__1920x1080_crop-fit_optimize_subsampling-2-229.png?w=1200&fm=png"),
    (0x1038, &[0x2290], "ARCTIS NOVA PRO OMNI",
        "https://images.ctfassets.net/hmm5mo4qf4mf/1VkqkV7Z3WN1ygbODUmPmH/173e839d023259f2b94b667288d5cf20/arctis_nova_pro_omni_black_pdp_img_buy_01.png?w=1200&fm=png"),
    (0x1038, &[0x230a], "ARCTIS GAMEBUDS",
        "https://images.ctfassets.net/hmm5mo4qf4mf/4Q4DUln5YTWy7OQ5LHN1io/77995692ad7475c7f83aaaff5406c755/arctis_gamebuds_black_pdp_img_buy_01.png__1920x1080_crop-fit_optimize_subsampling-2-3676.png?w=1200&fm=png"),
    (0x1038, &[0x12b3, 0x12b6], "ARCTIS 1 WIRELESS",
        "https://images.ctfassets.net/hmm5mo4qf4mf/2z15BO9DoiaHGFDScfMYQP/8950a995fde61901622c746b4bc17664/buyimg_arctis1w_main_005.png__1920x1080_crop-fit_optimize_subsampling-2-2157.png?w=1200&fm=png"),
    (0x1038, &[0x12d5], "ARCTIS 7P",
        "https://images.ctfassets.net/hmm5mo4qf4mf/1qGyg92AknJu72FmENPja8/62655911d0ac1ef4777f2442c9f36ce2/a7p_black_buyimg_02.png?w=1200&fm=png"),
    (0x1038, &[0x12d7], "ARCTIS 7X",
        "https://images.ctfassets.net/hmm5mo4qf4mf/46Q2w7GTtxMEmkZj7KNnaH/a554d12a79403fc1698b0828cbe2974f/a7x_buyimg_02.png__1920x1080_crop-fit_optimize_subsampling-2-1869.png?w=1200&fm=png"),
    (0x1038, &[0x220e, 0x2212, 0x2216, 0x2236], "ARCTIS 7+",
        "https://images.ctfassets.net/hmm5mo4qf4mf/6fv8fhcGE0CGNbMSr4xoB2/75f115fe4c7e3b1681279f8d792f1a7e/imgbuy_arctis_7_black_5.png?w=1200&fm=png"),
    (0x1038, &[0x12c2, 0x12c4], "ARCTIS 9",
        "https://images.ctfassets.net/hmm5mo4qf4mf/4Uj9CzfA8DEnFs6XmrTj0U/4707fc345c7bde4d049133f01a9ee2e7/a9_buyimg_02.png__1920x1080_crop-fit_optimize_subsampling-2-1889.png?w=1200&fm=png"),
    (0x1038, &[0x1290], "ARCTIS PRO WIRELESS",
        "https://images.ctfassets.net/hmm5mo4qf4mf/4IpmhTPeyAnIG2aFddyYlA/d0f5d4ce9919ba6dcacac33f0e17e453/purchase-gallery-apro-wireless-hero.png__1920x1080_crop-fit_optimize_subsampling-2-2318.png?w=1200&fm=png"),
    (0x03f0, &[0x0696, 0x018b], "CLOUD II WIRELESS",
        "https://cdn.shopify.com/s/files/1/0561/8345/5901/files/hyperx_cloud_ii_wireless_1_main.jpg?v=1763563198&width=1200"),
    (0x0951, &[0x1718], "CLOUD II WIRELESS",
        "https://cdn.shopify.com/s/files/1/0561/8345/5901/files/hyperx_cloud_ii_wireless_1_main.jpg?v=1763563198&width=1200"),
    (0x03f0, &[0x089d, 0x03cc], "CLOUD III",
        "https://cdn.shopify.com/s/files/1/0561/8345/5901/files/hyperx_cloud_iii_red_66x0049_main_1_c34cc86e-20fb-464e-99c2-c898f103089b.jpg?v=1788484558&width=1200"),
    (0x03f0, &[0x02cc], "CLOUD III S WIRELESS",
        "https://cdn.shopify.com/s/files/1/0561/8345/5901/files/hyperx_cloud_iii_s_wireless_black_a59yzaa_main_1.jpg?v=1794272259&width=1200"),
    (0x03f0, &[0x098d], "CLOUD ALPHA WIRELESS",
        "https://cdn.shopify.com/s/files/1/0561/8345/5901/files/hyperx_cloud_alpha_wireless_1_main_99b8c28d-57bd-42df-bc89-b1d776d5d1d5.jpg?v=1763563176&width=1200"),
    (0x0951, &[0x16ed], "CLOUD ALPHA S",
        "https://cdn.shopify.com/s/files/1/0561/8345/5901/files/hyperx_cloud_alpha_s_blackblue_1_main_291f30c8-b6d0-4201-9499-daec2090a781.jpg?v=1772886080&width=1200"),
    (0x1532, &[0x1014], "BLACKSHARK V2 PRO",
        "https://medias-p1.phoenix.razer.com/sys-master-phoenix-images-container/h38/hd9/9761351008286/blackshark-v2-pro-ps-black-500x500.png"),
];

/// Nome del modello e indirizzo della foto.
pub fn cerca((vendor, product): (u16, u16)) -> Option<(&'static str, &'static str)> {
    FOTO.iter()
        .find(|(v, p, ..)| *v == vendor && p.contains(&product))
        .map(|&(_, _, nome, url)| (nome, url))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ogni_foto_e_di_una_cuffia_supportata() {
        let driver = cuffie::dispositivi::tutti();
        for (vendor, product, nome, url) in FOTO {
            assert!(url.starts_with("https://"), "{nome}");
            for p in *product {
                let noto = |d: &Box<dyn cuffie::dispositivi::Driver>| {
                    d.vendor_id() == *vendor && d.product_ids().contains(p)
                };
                assert!(driver.iter().any(noto), "{nome}: {vendor:04x}:{p:04x}");
                assert_eq!(cerca((*vendor, *p)).unwrap().0, *nome, "codice ripetuto");
            }
        }
    }
}
