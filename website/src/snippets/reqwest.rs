mod generated;

use generated::{Api, BusServiceNumber, GetBusArrivalResponse};
use satay_reqwest::{ReqwestActionExt, reqwest};
use std::{env, error::Error};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let api = Api::new().account_key(env::var("LTA_ACCOUNT_KEY")?);
    let action = api
        .bus()
        .get_arrival(83139)
        .service_no(BusServiceNumber::try_new("15")?);

    let client = reqwest::Client::new();
    let response = action.send_with(&client).await?;

    if let GetBusArrivalResponse::Ok(arrival) = response {
        println!("{} services", arrival.services.len());
    }
    Ok(())
}
