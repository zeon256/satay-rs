const action = api.bus.getBusArrival({ busStopCode: 83139 });
const request = action.request().unwrap();

const reply = await transport.send(request);

const response = action.decode({
  status: reply.status,
  headers: reply.headers,
  body: reply.body,
});
