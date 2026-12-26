import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import { Api } from "./generated";

const api = new Api({ accountKeyAuth: "secret" });
const action = api.bus.getBusArrival({ busStopCode: 83139 });

test("asks for the right stop", () => {
  const request = action.request().unwrap();

  expect(request.url).toContain("?BusStopCode=83139");
  expect(request.headers).toMatchObject({ AccountKey: "secret" });
});

test("reads a saved reply", () => {
  const response = action.decode({
    status: 200,
    headers: {},
    body: readFileSync("arrival.json", "utf8"),
  });

  expect(response.unwrap()).toMatchObject({
    ok: true,
    body: { busStopCode: 83139 },
  });
});

test("survives an outage", () => {
  const response = action.decode({
    status: 503,
    headers: {},
    body: "Down for maintenance",
  });

  expect(response.unwrap()).toMatchObject({
    ok: false,
    statusCode: 503,
  });
});
