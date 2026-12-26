import { Api, send } from "./generated";

const api = new Api({ accountKeyAuth: process.env.LTA_ACCOUNT_KEY });
const action = api.bus.getBusArrival({
  busStopCode: 83139,
  serviceNo: "15",
});

const response = await send(action);

if (response.isOk() && response.value.ok) {
  console.log(`${response.value.body.services.length} services`);
}
