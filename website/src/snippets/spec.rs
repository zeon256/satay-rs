pub struct Bus {
    pub service_no: BusServiceNo,
    pub direction: BusDirection,
    pub category: BusCategory,
    pub loop_desc: Option<String>,
}

#[nutype(validate(len_char_max = 5))]
pub struct BusServiceNo(String);

#[nutype(validate(greater_or_equal = 1, less_or_equal = 2))]
pub struct BusDirection(u8);

pub enum BusCategory {
    Express,
    Feeder,
    Trunk,
}
