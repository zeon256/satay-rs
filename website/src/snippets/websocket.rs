mod error;
mod generated;
mod transport;
mod wire;

use generated::{Api, BusServiceNumber, GetBusArrivalResponse};
use std::{env, error::Error};
use transport::{TungsteniteActionExt, TungsteniteTransport};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let api = Api::new().account_key(env::var("LTA_ACCOUNT_KEY")?);
    let action = api
        .bus()
        .get_arrival(83139)
        .service_no(BusServiceNumber::try_new("15")?);

    let server = "127.0.0.1:8080".parse()?;
    let mut client = TungsteniteTransport::connect(server).await?;
    let response = action.send_over_ws(&mut client).await?;
    client.close().await?;

    if let GetBusArrivalResponse::Ok(arrival) = response {
        println!("{} services", arrival.services.len());
    }
    Ok(())
}
