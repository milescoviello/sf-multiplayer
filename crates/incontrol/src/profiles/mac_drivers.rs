use super::native_mac::xbox_one_driver_mac_profile;
use super::native_mac::xbox360_driver_mac_profile;
use crate::{NativeInputDeviceProfile, usb};

pub fn afterglow_prismatic_xbox_one_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox_one_driver_mac_profile().known_as(
        "Afterglow Prismatic Xbox One Controller",
        "Afterglow Prismatic Xbox One Controller on Mac",
        vec![usb(3695, 313)],
    )
}

pub fn betaop_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as("BETAOP Controller", "BETAOP Controller on Mac", vec![usb(4544, 21766)])
}

pub fn batarang_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as("Batarang Controller", "Batarang Controller on Mac", vec![usb(5604, 16144)])
}

pub fn big_ben_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as("Big Ben Controller", "Big Ben Controller on Mac", vec![usb(5227, 1537)])
}

pub fn ea_sports_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as("EA Sports Controller", "EA Sports Controller on Mac", vec![usb(3695, 305)])
}

pub fn game_stop_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "GameStop Controller",
        "GameStop Controller on Mac",
        vec![usb(3695, 1025), usb(3695, 769), usb(4779, 770), usb(7085, 63745)],
    )
}

pub fn guitar_hero_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Guitar Hero Controller",
        "Guitar Hero Controller on Mac",
        vec![usb(5168, 18248)],
    )
}

pub fn hori_real_arcade_pro_v_kai_fighting_stick_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "HORI Real Arcade Pro V Kai Fighting Stick",
        "HORI Real Arcade Pro V Kai Fighting Stick on Mac",
        vec![usb(9414, 21774), usb(3853, 120)],
    )
}

pub fn hori_real_arcade_pro_vx_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "HORI Real Arcade Pro VX",
        "HORI Real Arcade Pro VX on Mac",
        vec![usb(3853, 27)],
    )
}

pub fn hori_blue_solo_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Hori Blue Solo Controller ",
        "Hori Blue Solo Controller\ton Mac",
        vec![usb(7085, 64001)],
    )
}

pub fn hori_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as("Hori Controller", "Hori Controller on Mac", vec![usb(7085, 21760)])
}

pub fn hori_doa4_arcade_stick_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Hori DOA4 Arcade Stick",
        "Hori DOA4 Arcade Stick on Mac",
        vec![usb(3853, 10)],
    )
}

pub fn hori_ex2_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Hori EX2 Controller",
        "Hori EX2 Controller on Mac",
        vec![usb(3853, 13), usb(7085, 62721), usb(9414, 21760)],
    )
}

pub fn hori_fight_stick_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as("Hori Fight Stick", "Hori Fight Stick on Mac", vec![usb(3853, 13)])
}

pub fn hori_fighting_stick_ex2_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Hori Fighting Stick EX2",
        "Hori Fighting Stick EX2 on Mac",
        vec![usb(3853, 10), usb(7085, 62725), usb(3853, 13)],
    )
}

pub fn hori_fighting_stick_vx_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Hori Fighting Stick VX",
        "Hori Fighting Stick VX on Mac",
        vec![usb(7085, 62723), usb(9414, 21762)],
    )
}

pub fn hori_pad_ex_turbo_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Hori Pad EX Turbo Controller",
        "Hori Pad EX Turbo Controller on Mac",
        vec![usb(3853, 12)],
    )
}

pub fn hori_real_arcade_pro_ex_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Hori Real Arcade Pro EX",
        "Hori Real Arcade Pro EX on Mac",
        vec![usb(7085, 62724)],
    )
}

pub fn hori_real_arcade_pro_ex_premium_vlx_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Hori Real Arcade Pro EX Premium VLX",
        "Hori Real Arcade Pro EX Premium VLX on Mac",
        vec![usb(7085, 62726)],
    )
}

pub fn hori_real_arcade_pro_exse_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Hori Real Arcade Pro EX SE",
        "Hori Real Arcade Pro EX SE on Mac",
        vec![usb(3853, 22)],
    )
}

pub fn hori_real_arcade_pro_hayabusa_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Hori Real Arcade Pro Hayabusa",
        "Hori Real Arcade Pro Hayabusa on Mac",
        vec![usb(3853, 99)],
    )
}

pub fn hori_real_arcade_pro_vxsa_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Hori Real Arcade Pro VX SA",
        "Hori Real Arcade Pro VX SA on Mac",
        vec![usb(7085, 62722)],
    )
}

pub fn hori_xbox360_gem_pad_ex_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Hori Xbox 360 Gem Pad Ex",
        "Hori Xbox 360 Gem Pad Ex on Mac",
        vec![usb(9414, 21773)],
    )
}

pub fn hori_xbox_one_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox_one_driver_mac_profile().known_as(
        "Hori Xbox One Controller",
        "Hori Xbox One Controller on Mac",
        vec![usb(3853, 103)],
    )
}

pub fn ion_drum_rocker_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as("Ion Drum Rocker", "Ion Drum Rocker on Mac", vec![usb(7085, 304)])
}

pub fn joytek_xbox360_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Joytek Xbox 360 Controller",
        "Joytek Xbox 360 Controller on Mac",
        vec![usb(5678, 48879)],
    )
}

pub fn konami_dance_pad_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as("Konami Dance Pad", "Konami Dance Pad on Mac", vec![usb(4779, 4)])
}

pub fn logitech_chill_stream_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Logitech Chill Stream Controller",
        "Logitech Chill Stream Controller on Mac",
        vec![usb(1133, 49730)],
    )
}

pub fn logitech_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as("Logitech Controller", "Logitech Controller on Mac", vec![usb(1133, 62209)])
}

pub fn logitech_f310_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Logitech F310 Controller",
        "Logitech F310 Controller on Mac",
        vec![usb(1133, 49693)],
    )
}

pub fn logitech_f510_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Logitech F510 Controller",
        "Logitech F510 Controller on Mac",
        vec![usb(1133, 49694)],
    )
}

pub fn logitech_f710_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Logitech F710 Controller",
        "Logitech F710 Controller on Mac",
        vec![usb(1133, 49695)],
    )
}

pub fn logitech_g920_racing_wheel_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Logitech G920 Racing Wheel",
        "Logitech G920 Racing Wheel on Mac",
        vec![usb(1133, 49761)],
    )
}

pub fn mlg_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as("MLG Controller", "MLG Controller on Mac", vec![usb(7085, 61475)])
}

pub fn mvcte_stick_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "MVC TE Stick",
        "MVC TE Stick on Mac",
        vec![usb(7085, 61497), usb(1848, 46904)],
    )
}

pub fn mad_catz_arcade_stick_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Mad Catz Arcade Stick",
        "Mad Catz Arcade Stick on Mac",
        vec![usb(1848, 18264)],
    )
}

pub fn mad_catz_brawl_stick_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as("Mad Catz Brawl Stick", "Mad Catz Brawl Stick on Mac", vec![usb(7085, 61465)])
}

pub fn mad_catz_cod_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Mad Catz COD Controller",
        "Mad Catz COD Controller on Mac",
        vec![usb(7085, 61477)],
    )
}

pub fn mad_catz_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Mad Catz Controller",
        "Mad Catz Controller on Mac",
        vec![usb(1848, 18198), usb(7085, 63746), usb(7085, 61642)],
    )
}

pub fn mad_catz_fps_pro_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as("Mad Catz FPS Pro", "Mad Catz FPS Pro on Mac", vec![usb(7085, 61479)])
}

pub fn mad_catz_fight_pad_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Mad Catz FightPad Controller",
        "Mad Catz FightPad Controller on Mac",
        vec![usb(7085, 61480), usb(1848, 18216)],
    )
}

pub fn mad_catz_fight_pad_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as("Mad Catz FightPad", "Mad Catz FightPad on Mac", vec![usb(7085, 61486)])
}

pub fn mad_catz_micro_con_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Mad Catz MicroCon Controller",
        "Mad Catz MicroCon Controller on Mac",
        vec![usb(1848, 18230)],
    )
}

pub fn mad_catz_micro_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Mad Catz Micro Controller",
        "Mad Catz Micro Controller on Mac",
        vec![usb(1848, 18230)],
    )
}

pub fn mad_catz_portable_drum_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Mad Catz Portable Drum",
        "Mad Catz Portable Drum on Mac",
        vec![usb(1848, 39025)],
    )
}

pub fn mad_catz_pro_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Mad Catz Pro Controller",
        "Mad Catz Pro Controller on Mac",
        vec![usb(1848, 18214)],
    )
}

pub fn mad_catz_sf4_fight_stick_round2_te_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Mad Catz SF4 Fight Stick Round 2 TE",
        "Mad Catz SF4 Fight Stick Round 2 TE on Mac",
        vec![usb(7085, 61496)],
    )
}

pub fn mad_catz_sf4_fight_stick_se_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Mad Catz SF4 Fight Stick SE",
        "Mad Catz SF4 Fight Stick SE on Mac",
        vec![usb(1848, 18200)],
    )
}

pub fn mad_catz_sf4_fight_stick_te_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Mad Catz SF4 Fight Stick TE",
        "Mad Catz SF4 Fight Stick TE on Mac",
        vec![usb(1848, 18232)],
    )
}

pub fn mad_catz_ssf4_chun_li_fight_stick_te_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Mad Catz SSF4 Chun-Li Fight Stick TE",
        "Mad Catz SSF4 Chun-Li Fight Stick TE on Mac",
        vec![usb(7085, 61501)],
    )
}

pub fn mad_catz_ssf4_fight_stick_te_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Mad Catz SSF4 Fight Stick TE",
        "Mad Catz SSF4 Fight Stick TE on Mac",
        vec![usb(1848, 63288)],
    )
}

pub fn mad_catz_saitek_av8_r02_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Mad Catz Saitek AV8R02",
        "Mad Catz Saitek AV8R02 on Mac",
        vec![usb(1848, 52009)],
    )
}

pub fn mat_catz_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as("Mat Catz Controller", "Mat Catz Controller on Mac", vec![usb(7085, 61462)])
}

pub fn microsoft_xbox360_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Microsoft Xbox 360 Controller",
        "Microsoft Xbox 360 Controller on Mac",
        vec![usb(1118, 654), usb(1118, 655), usb(3695, 672), usb(1118, 672)],
    )
}

pub fn microsoft_xbox_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Microsoft Xbox Controller",
        "Microsoft Xbox Controller on Mac",
        vec![
            usb(u16::MAX, u16::MAX),
            usb(1118, 649),
            usb(1118, 648),
            usb(1118, 645),
            usb(1118, 514),
            usb(1118, 647),
            usb(1118, 648),
        ],
    )
}

pub fn microsoft_xbox_one_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox_one_driver_mac_profile().known_as(
        "Microsoft Xbox One Controller",
        "Microsoft Xbox One Controller on Mac",
        vec![usb(1118, 721), usb(1118, 733), usb(1118, 746)],
    )
}

pub fn microsoft_xbox_one_elite_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox_one_driver_mac_profile().known_as(
        "Microsoft Xbox One Elite Controller",
        "Microsoft Xbox One Elite Controller on Mac",
        vec![usb(1118, 739)],
    )
}

pub fn nacon_gc100_xf_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Nacon GC-100XF Controller",
        "Nacon GC-100XF Controller on Mac",
        vec![usb(4553, 22000)],
    )
}

pub fn pdp_afterglow_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "PDP Afterglow Controller",
        "PDP Afterglow Controller on Mac",
        vec![
            usb(3695, 1043),
            usb(9414, 64252),
            usb(7085, 63751),
            usb(9414, 64253),
            usb(7085, 63744),
            usb(3695, 275),
            usb(3695, 63744),
            usb(3695, 531),
            usb(4779, 769),
        ],
    )
}

pub fn pdp_marvel_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as("PDP Marvel Controller", "PDP Marvel Controller on Mac", vec![usb(3695, 327)])
}

pub fn pdp_tron_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as("PDP Tron Controller", "PDP Tron Controller on Mac", vec![usb(7085, 63747)])
}

pub fn pdp_versus_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "PDP Versus Controller",
        "PDP Versus Controller on Mac",
        vec![usb(7085, 63748)],
    )
}

pub fn pdp_xbox_one_arcade_stick_mac_profile() -> NativeInputDeviceProfile {
    xbox_one_driver_mac_profile().known_as(
        "PDP Xbox One Arcade Stick",
        "PDP Xbox One Arcade Stick on Mac",
        vec![usb(3695, 348)],
    )
}

pub fn pdp_xbox_one_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox_one_driver_mac_profile().known_as(
        "PDP Xbox One Controller",
        "PDP Xbox One Controller on Mac",
        vec![usb(3695, 314)],
    )
}

pub fn powerafus1_on_tournament_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "POWER A FUS1ON Tournament Controller",
        "POWER A FUS1ON Tournament Controller on Mac",
        vec![usb(9414, 21399)],
    )
}

pub fn power_a_airflow_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "PowerA Airflow Controller",
        "PowerA Airflow Controller on Mac",
        vec![usb(5604, 16138)],
    )
}

pub fn power_a_mini_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "PowerA Mini Controller",
        "PowerA Mini Controller on Mac",
        vec![usb(9414, 21530)],
    )
}

pub fn power_a_mini_pro_ex_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "PowerA Mini Pro Ex Controller",
        "PowerA Mini Pro Ex Controller on Mac",
        vec![usb(5604, 16128), usb(9414, 21274), usb(9414, 21248)],
    )
}

pub fn power_a_mini_xbox_one_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox_one_driver_mac_profile().known_as(
        "Power A Mini Xbox One Controller",
        "Power A Mini Xbox One Controller on Mac",
        vec![usb(9414, 21562)],
    )
}

pub fn power_a_spectra_illuminated_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "PowerA Spectra Illuminated Controller",
        "PowerA Spectra Illuminated Controller on Mac",
        vec![usb(9414, 21546)],
    )
}

pub fn pro_ex_xbox360_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Pro EX Xbox 360 Controller",
        "Pro EX Xbox 360 Controller on Mac",
        vec![usb(9414, 21258)],
    )
}

pub fn pro_ex_xbox_one_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox_one_driver_mac_profile().known_as(
        "Pro EX Xbox One Controller",
        "Pro EX Xbox One Controller on Mac",
        vec![usb(9414, 21562)],
    )
}

pub fn qanba_fight_stick_plus_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Qanba Fight Stick Plus",
        "Qanba Fight Stick Plus on Mac",
        vec![usb(1848, 48879)],
    )
}

pub fn razer_atrox_arcade_stick_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Razer Atrox Arcade Stick",
        "Razer Atrox Arcade Stick on Mac",
        vec![usb(5426, 2560), usb(9414, 20480)],
    )
}

pub fn razer_onza_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Razer Onza Controller",
        "Razer Onza Controller on Mac",
        vec![usb(7085, 64769), usb(5769, 64769)],
    )
}

pub fn razer_onza_te_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Razer Onza TE Controller",
        "Razer Onza TE Controller on Mac",
        vec![usb(7085, 64768), usb(5769, 64768)],
    )
}

pub fn razer_sabertooth_elite_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Razer Sabertooth Elite Controller",
        "Razer Sabertooth Elite Controller on Mac",
        vec![usb(5769, 65024), usb(9414, 23812)],
    )
}

pub fn razer_strike_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Razer Strike Controller",
        "Razer Strike Controller on Mac",
        vec![usb(5769, 1)],
    )
}

pub fn razer_wildcat_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Razer Wildcat Controller",
        "Razer Wildcat Controller on Mac",
        vec![usb(5426, 2563)],
    )
}

pub fn red_octane_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Red Octane Controller",
        "Red Octane Controller on Mac",
        vec![usb(5168, 63489), usb(5168, 672)],
    )
}

pub fn rock_band_drums_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as("Rock Band Drums", "Rock Band Drums on Mac", vec![usb(7085, 3)])
}

pub fn rock_band_guitar_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as("Rock Band Guitar", "Rock Band Guitar on Mac", vec![usb(7085, 2)])
}

pub fn rock_candy_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as("Rock Candy Controller", "Rock Candy Controller on Mac", vec![usb(3695, 287)])
}

pub fn rock_candy_xbox360_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Rock Candy Xbox 360 Controller",
        "Rock Candy Xbox 360 Controller on Mac",
        vec![usb(3695, 543), usb(9414, 64254)],
    )
}

pub fn rock_candy_xbox_one_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox_one_driver_mac_profile().known_as(
        "Rock Candy Xbox One Controller",
        "Rock Candy Xbox One Controller on Mac",
        vec![usb(3695, 326), usb(3695, 582), usb(3695, 838)],
    )
}

pub fn saitek_xbox360_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Saitek Xbox 360 Controller",
        "Saitek Xbox 360 Controller on Mac",
        vec![usb(1848, 51970)],
    )
}

pub fn tsz_pelican_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "TSZ Pelican Controller",
        "TSZ Pelican Controller on Mac",
        vec![usb(3695, 513)],
    )
}

pub fn thrustmaster_ferrari458_racing_wheel_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Thrustmaster Ferrari 458 Racing Wheel",
        "Thrustmaster Ferrari 458 Racing Wheel on Mac",
        vec![usb(9414, 23296), usb(9414, 23299)],
    )
}

pub fn thrustmaster_gpx_controller_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Thrustmaster GPX Controller",
        "Thrustmaster GPX Controller on Mac",
        vec![usb(1103, 45862), usb(9414, 23298)],
    )
}

pub fn trust_predator_joystick_mac_profile() -> NativeInputDeviceProfile {
    xbox360_driver_mac_profile().known_as(
        "Trust Predator Joystick",
        "Trust Predator Joystick on Mac",
        vec![usb(2064, 3)],
    )
}
