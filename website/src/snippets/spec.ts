export interface Bus {
  serviceNo: string;
  direction: number;
  category: "EXPRESS" | "FEEDER" | "TRUNK";
  loopDesc?: string;
}

export const BusSchema = z.codec(
  z.object({
    ServiceNo: z.string().max(5),
    Direction: z.number().int().min(1).max(2),
    Category: z.enum(["EXPRESS", "FEEDER", "TRUNK"]),
    LoopDesc: z.string().optional(),
  }),
  /* … */
);
