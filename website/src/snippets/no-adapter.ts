import { Api } from "./generated";

const api = new Api({ accountKeyAuth: process.env.LTA_ACCOUNT_KEY });
const action = api.bus.getBusArrival({
  busStopCode: 83139,
  serviceNo: "15",
});

const { method, url, headers, body } = action.request().unwrap();
const reply = await fetch(url, { method, headers, body });
const response = action.decode({
  status: reply.status,
  headers: Object.fromEntries(reply.headers),
  body: await reply.text(),
});

if (response.isOk() && response.value.ok) {
  console.log(`${response.value.body.services.length} services`);
}
