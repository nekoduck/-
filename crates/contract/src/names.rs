//! Street names. A pure function of (salt, id, language): no registry of people exists anywhere.

use crate::basics::*;
use crate::brain::Lang;

const ZH: [&str; 48] = [
    "阿彪", "老猫", "铁头", "三眼", "豁牙", "瘸强", "二饼", "麻杆", "秃鹫", "黑皮", "小刀", "胖头", "耗子", "阿鬼", "大嘴", "烟枪",
    "冬瓜", "斜眼", "阿炳", "火柴", "砖头", "老蔫", "泥鳅", "铜锣", "阿蛮", "独耳", "酒糟", "板牙", "阿旺", "螺丝", "灰狗", "长脚",
    "阿细", "鼓眼", "皮蛋", "老闷", "竹竿", "阿福", "锈钉", "哑巴", "山炮", "阿宽", "扁担", "白毛", "老姜", "豆芽", "阿坤", "破锣",
];

const EN: [&str; 48] = [
    "Biff", "Tomcat", "Brick", "Three-Eye", "Gap", "Limpy", "Deuce", "Stilts", "Buzzard", "Soot", "Shiv", "Lardo", "Ratso", "Spook", "Yap",
    "Chimney", "Melon", "Squint", "Benny", "Matches", "Slab", "Mope", "Eel", "Gong", "Brute", "One-Ear", "Dregs", "Bucky", "Lucky", "Screw",
    "Mutt", "Lanky", "Slim", "Bug-Eye", "Egg", "Mum", "Pole", "Happy", "Rusty", "Mute", "Hick", "Wide", "Yoke", "Whitey", "Ginger", "Sprout",
    "Kid", "Clang",
];

/// The same (salt, id, lang) always gives the same name; the first 48 ids of a street never collide.
pub fn agent_name(salt: u64, id: AgentId, lang: Lang) -> String {
    let list: &[&str; 48] = match lang {
        Lang::Zh => &ZH,
        Lang::En => &EN,
    };
    let mut order: Vec<usize> = (0..list.len()).collect();
    Rng::new(salt ^ 0x5EED_0F_A_57EE7).shuffle(&mut order);
    let k = id.0.saturating_sub(1) as usize;
    let base = list[order[k % list.len()]];
    let round = k / list.len();
    if round == 0 {
        base.to_string()
    } else {
        match lang {
            Lang::Zh => format!("小{}{}", base, round + 1),
            Lang::En => format!("{} {}", base, round + 1),
        }
    }
}
