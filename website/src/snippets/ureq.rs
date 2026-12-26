mod generated;

use generated::{Api, BusServiceNumber, GetBusArrivalResponse};
use satay_ureq::{UreqActionExt, ureq};
use std::{env, error::Error};

fn main() -> Result<(), Box<dyn Error>> {
    let api = Api::new().account_key(env::var("LTA_ACCOUNT_KEY")?);
    let action = api
        .bus()
        .get_arrival(83139)
        .service_no(BusServiceNumber::try_new("15")?);

    let client: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .build()
        .into();
    let response = action.send_with(&client)?;

    if let GetBusArrivalResponse::Ok(arrival) = response {
        println!("{} services", arrival.services.len());
    }
    Ok(())
}
