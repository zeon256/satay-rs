mod generated;

use generated::GetBusArrivalAction;
use generated::{Api, BusServiceNumber, GetBusArrivalResponse};
use satay_runtime::ResponseParts;
use std::{env, error::Error, mem};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let api = Api::new().account_key(env::var("LTA_ACCOUNT_KEY")?);
    let action = api
        .bus()
        .get_arrival(83139)
        .service_no(BusServiceNumber::try_new("15")?);

    let client = reqwest::Client::new();
    let request: reqwest::Request = action.request()?.try_into()?;
    let mut reply = client.execute(request).await?;
    let parts = ResponseParts {
        status: reply.status(),
        headers: mem::take(reply.headers_mut()),
        body: reply.bytes().await?,
    };
    let response = GetBusArrivalAction::<String>::decode(parts.as_bytes())?;

    if let GetBusArrivalResponse::Ok(arrival) = response {
        println!("{} services", arrival.services.len());
    }
    Ok(())
}
