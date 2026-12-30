//! The engine's own powers are not always the nearest float: of 8,388,608 cube roots of random numbers, 24 are the next one.

const LOGARITHMS: [u64; 129] = [
    0x0000_0000_0000_0000,
    0x3f7f_e02a_6b10_6789,
    0x3f8f_c0a8_b0fc_03e4,
    0x3f97_b91b_07d5_b11b,
    0x3f9f_829b_0e78_3300,
    0x3fa3_9e87_b9fe_bd60,
    0x3fa7_7458_f632_dcfc,
    0x3fab_42dd_7119_71bf,
    0x3faf_0a30_c011_62a6,
    0x3fb1_6536_eea3_7ae1,
    0x3fb3_41d7_961b_d1d1,
    0x3fb5_1b07_3f06_183f,
    0x3fb6_f0d2_8ae5_6b4c,
    0x3fb8_c345_d631_9b21,
    0x3fba_926d_3a4a_d563,
    0x3fbc_5e54_8f5b_c743,
    0x3fbe_2707_6e2a_f2e6,
    0x3fbf_ec91_31db_eabb,
    0x3fc0_d77e_7cd0_8e59,
    0x3fc1_b72a_d52f_67a0,
    0x3fc2_9552_f81f_f523,
    0x3fc3_71fc_201e_8f74,
    0x3fc4_4d2b_6ccb_7d1e,
    0x3fc5_26e5_e3a1_b438,
    0x3fc5_ff30_70a7_93d4,
    0x3fc6_d60f_e719_d21d,
    0x3fc7_ab89_0210_d909,
    0x3fc8_7fa0_6520_c911,
    0x3fc9_525a_9cf4_56b4,
    0x3fca_23bc_1fe2_b563,
    0x3fca_f3c9_4e80_bff3,
    0x3fcb_c286_742d_8cd6,
    0x3fcc_8ff7_c79a_9a22,
    0x3fcd_5c21_6b4f_bb91,
    0x3fce_2707_6e2a_f2e6,
    0x3fce_f0ad_cbdc_5936,
    0x3fcf_b918_6d5e_3e2b,
    0x3fd0_4025_94b4_d041,
    0x3fd0_a324_e273_90e3,
    0x3fd1_058b_f9ae_4ad5,
    0x3fd1_675c_abab_a60e,
    0x3fd1_c898_c169_99fb,
    0x3fd2_2941_fbcf_7966,
    0x3fd2_895a_13de_86a3,
    0x3fd2_e8e2_bae1_1d31,
    0x3fd3_47dd_9a98_7d55,
    0x3fd3_a64c_5569_45ea,
    0x3fd4_0430_8686_a7e4,
    0x3fd4_618b_c21c_5ec2,
    0x3fd4_be5f_9577_78a1,
    0x3fd5_1aad_872d_f82d,
    0x3fd5_7677_1745_5a6c,
    0x3fd5_d1bd_bf58_09ca,
    0x3fd6_2c82_f2b9_c795,
    0x3fd6_86c8_1e9b_14af,
    0x3fd6_e08e_aa2b_a1e4,
    0x3fd7_39d7_f6bb_d007,
    0x3fd7_92a5_5fdd_47a2,
    0x3fd7_eaf8_3b82_afc3,
    0x3fd8_42d1_da1e_8b17,
    0x3fd8_9a33_86c1_425b,
    0x3fd8_f11e_8736_62c8,
    0x3fd9_4794_1c21_16fb,
    0x3fd9_9d95_8117_e08b,
    0x3fd9_f323_ecbf_984c,
    0x3fda_4840_90e5_bb0a,
    0x3fda_9cec_9a9a_084a,
    0x3fda_f129_3247_786b,
    0x3fdb_44f7_7bcc_8f63,
    0x3fdb_9858_9693_10fb,
    0x3fdb_eb4d_9da7_1b7c,
    0x3fdc_3dd7_a7cd_ad4d,
    0x3fdc_8ff7_c79a_9a22,
    0x3fdc_e1af_0b85_f3eb,
    0x3fdd_32fe_7e00_ebd5,
    0x3fdd_83e7_258a_2f3e,
    0x3fdd_d46a_04c1_c4a1,
    0x3fde_2488_1a7c_6c26,
    0x3fde_7442_61d6_8788,
    0x3fde_c399_d246_8cc0,
    0x3fdf_128f_5faf_06ed,
    0x3fdf_6123_fa70_28ac,
    0x3fdf_af58_8f78_f31f,
    0x3fdf_fd2e_0857_f498,
    0x3fe0_2552_a5a5_d0ff,
    0x3fe0_4bdf_9da9_26d2,
    0x3fe0_723e_5c1c_df40,
    0x3fe0_986f_4f57_3521,
    0x3fe0_be72_e425_2a83,
    0x3fe0_e449_85d1_cc8c,
    0x3fe1_09f3_9e2d_4c97,
    0x3fe1_2f71_9593_efbc,
    0x3fe1_54c3_d2f4_d5ea,
    0x3fe1_79ea_bbd8_99a1,
    0x3fe1_9ee6_b467_c96f,
    0x3fe1_c3b8_1f71_3c25,
    0x3fe1_e85f_5e70_40d0,
    0x3fe2_0cdc_d192_ab6e,
    0x3fe2_3130_d7be_bf43,
    0x3fe2_555b_ce98_f7cb,
    0x3fe2_795e_1289_b11b,
    0x3fe2_9d37_fec2_b08b,
    0x3fe2_c0e9_ed44_8e8c,
    0x3fe2_e474_36e4_0268,
    0x3fe3_07d7_334f_10be,
    0x3fe3_2b13_3912_1d71,
    0x3fe3_4e28_9d9c_e1d3,
    0x3fe3_7117_b547_47b6,
    0x3fe3_93e0_d356_2a1a,
    0x3fe3_b684_49ff_fc23,
    0x3fe3_d902_6a71_56fb,
    0x3fe3_fb5b_84d1_6f42,
    0x3fe4_1d8f_e846_72ae,
    0x3fe4_3f9f_e2f9_ce67,
    0x3fe4_618b_c21c_5ec2,
    0x3fe4_8353_d1ea_88df,
    0x3fe4_a4f8_5db0_3ebb,
    0x3fe4_c679_afcc_ee3a,
    0x3fe4_e7d8_11b7_5bb1,
    0x3fe5_0913_cc01_686b,
    0x3fe5_2a2d_265b_c5ab,
    0x3fe5_4b24_6799_9498,
    0x3fe5_6bf9_d5b3_f399,
    0x3fe5_8cad_b5cd_7989,
    0x3fe5_ad40_4c35_9f2d,
    0x3fe5_cdb1_dc6c_1765,
    0x3fe5_ee02_a924_1675,
    0x3fe6_0e32_f447_88d9,
    0x3fe6_2e42_fefa_39ef,
];

const POWERS_OF_TWO: [u64; 32] = [
    0x3ff0_0000_0000_0000,
    0x3ff0_59b0_d315_8574,
    0x3ff0_b558_6cf9_890f,
    0x3ff1_1301_d012_5b51,
    0x3ff1_72b8_3c7d_517b,
    0x3ff1_d487_3168_b9aa,
    0x3ff2_387a_6e75_6238,
    0x3ff2_9e9d_f51f_dee1,
    0x3ff3_06fe_0a31_b715,
    0x3ff3_71a7_373a_a9cb,
    0x3ff3_dea6_4c12_3422,
    0x3ff4_4e08_6061_892d,
    0x3ff4_bfda_d536_2a27,
    0x3ff5_342b_569d_4f82,
    0x3ff5_ab07_dd48_5429,
    0x3ff6_247e_b03a_5585,
    0x3ff6_a09e_667f_3bcd,
    0x3ff7_1f75_e8ec_5f74,
    0x3ff7_a114_73eb_0187,
    0x3ff8_2589_994c_ce13,
    0x3ff8_ace5_422a_a0db,
    0x3ff9_3737_b0cd_c5e5,
    0x3ff9_c491_82a3_f090,
    0x3ffa_5503_b23e_255d,
    0x3ffa_e89f_995a_d3ad,
    0x3ffb_7f76_f2fb_5e47,
    0x3ffc_199b_dd85_529c,
    0x3ffc_b720_dcef_9069,
    0x3ffd_5818_dcfb_a487,
    0x3ffd_fc97_337b_9b5f,
    0x3ffe_a4af_a2a4_90da,
    0x3fff_5076_5b6e_4540,
];

fn logarithm(x: f64) -> f64 {
    const MANTISSA: u64 = 0x000f_ffff_ffff_ffff;
    const HALF: u64 = 0x3fe0_0000_0000_0000;
    const LAST_BIT_KEPT: u32 = 45;
    let bits = x.to_bits();
    let twos = ((bits >> 52) & 0x7ff).cast_signed() - 1023;
    let mantissa = bits & MANTISSA;
    let near = (mantissa >> LAST_BIT_KEPT) + (mantissa >> (LAST_BIT_KEPT - 1) & 1);
    let away = f64::from_bits(near << LAST_BIT_KEPT | HALF) - f64::from_bits(mantissa | HALF);
    let share = away * (256.0 / (128 + near) as f64);
    let series = (share * 0.5 + 1.0) * share + (share * 0.25 + 1.0 / 3.0) * (share * share * share);
    f64::from_bits(LOGARITHMS[near as usize]) - series + std::f64::consts::LN_2 * twos as f64
}

fn exponential(x: f64) -> f64 {
    const PARTS_OF_TWO: f64 = 46.166_241_308_446_83;
    const ONE_PART: f64 = 0.021_660_849_392_498_29;
    let parts = (x * PARTS_OF_TWO).round_ties_even();
    let left = x - parts * ONE_PART;
    let series = (left * 0.5 + 1.0) * left + (left * (1.0 / 24.0) + 1.0 / 6.0) * (left * left * left);
    let part = f64::from_bits(POWERS_OF_TWO[(parts as i64 & 31) as usize]);
    (series * part + part) * f64::from_bits((((parts as i64) >> 5) + 1023).cast_unsigned() << 52)
}

pub fn cube_root(x: f32) -> f32 {
    const A_THIRD: f32 = 1.0 / 3.0;
    if x == 0.0 {
        return x;
    }
    exponential(logarithm(f64::from(x)) * f64::from(A_THIRD)) as f32
}

#[cfg(test)]
mod tests {
    use super::cube_root;

    #[test]
    fn roots_are_those_of_the_engine() {
        const PART: f32 = f32::from_bits(0x3400_0001);
        let of_the_engine = [
            (0, 0),
            (786_352, 0x3ee8_9564),
            (2_226_480, 0x3f24_84e3),
            (4_510_778, 0x3f50_2ca0),
            (8_250_921, 0x3f7e_9777),
        ];
        for (drawn, root) in of_the_engine {
            assert_eq!(cube_root(drawn as f32 * PART).to_bits(), root, "of {drawn}");
        }
    }
}
