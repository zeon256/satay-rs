let action = api.bus().get_arrival(83139);
let request = action.request()?;

let reply = transport.send(request).await?;

let response = GetBusArrivalAction::<String>::decode(ResponseParts {
    status: reply.status,
    headers: reply.headers,
    body: &reply.body,
})?;
