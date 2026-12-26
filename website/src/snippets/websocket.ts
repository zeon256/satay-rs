import { once } from "node:events";
import { Api } from "./generated";

const api = new Api({ accountKeyAuth: process.env.LTA_ACCOUNT_KEY });
const action = api.bus.getBusArrival({
  busStopCode: 83139,
  serviceNo: "15",
});

const socket = new WebSocket("ws://127.0.0.1:8080");
await once(socket, "open");
socket.send(JSON.stringify(action.request().unwrap()));
const [reply] = await once(socket, "message");
const response = action.decode(JSON.parse(reply.data));
socket.close();

if (response.isOk() && response.value.ok) {
  console.log(`${response.value.body.services.length} services`);
}
