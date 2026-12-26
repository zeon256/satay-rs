use crate::generated::{Api, GetBusArrivalAction, GetBusArrivalResponse};
use http::{HeaderMap, StatusCode};
use satay_runtime::ResponseParts;
use std::error::Error;

#[test]
fn asks_for_the_right_stop() -> Result<(), Box<dyn Error>> {
    let api = Api::new().account_key("secret");
    let request = api.bus().get_arrival(83139).request()?;

    assert_eq!(request.uri().query(), Some("BusStopCode=83139"));
    assert_eq!(request.headers()["AccountKey"], "secret");
    Ok(())
}

#[test]
fn reads_a_saved_reply() -> Result<(), Box<dyn Error>> {
    let response = GetBusArrivalAction::<String>::decode(ResponseParts {
        status: StatusCode::OK,
        headers: HeaderMap::new(),
        body: include_bytes!("arrival.json"),
    })?;

    let GetBusArrivalResponse::Ok(arrival) = response else {
        panic!("expected an arrival");
    };
    assert_eq!(arrival.bus_stop_code, 83139);
    Ok(())
}

#[test]
fn survives_an_outage() -> Result<(), Box<dyn Error>> {
    let response = GetBusArrivalAction::<String>::decode(ResponseParts {
        status: StatusCode::SERVICE_UNAVAILABLE,
        headers: HeaderMap::new(),
        body: b"Down for maintenance",
    })?;

    let GetBusArrivalResponse::UnexpectedStatus(status, _) = response else {
        panic!("expected an unexpected status");
    };
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    Ok(())
}
