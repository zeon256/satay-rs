import { Api, send, type FetchLike } from "./generated";

const fetchWithRetry: FetchLike = async (input, init) => {
  const reply = await fetch(input, init);
  return reply.status === 503 ? fetch(input, init) : reply;
};

const api = new Api({ accountKeyAuth: process.env.LTA_ACCOUNT_KEY });
const action = api.bus.getBusArrival({
  busStopCode: 83139,
  serviceNo: "15",
});

const response = await send(action, { fetch: fetchWithRetry });

if (response.isOk() && response.value.ok) {
  console.log(`${response.value.body.services.length} services`);
}
