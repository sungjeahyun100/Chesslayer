import type { Piece } from "../types";

export function movementInfo(piece: Piece): { movement: string; special?: string } {
  const { presentation, movement_override: override, rolled_movement: rolled } = piece;
  const rollLabel = rolled && piece.dice_roll
    ? `${rolled.additional_name ? `${rolled.additional_name} + ` : ""}🎲 ${piece.dice_roll} · ${rolled.name}`
    : undefined;
  return {
    movement: override?.quick ?? rollLabel ?? presentation?.quick_movement ?? (piece.description || piece.name),
    special: presentation?.quick_special_from_description ? piece.description : presentation?.quick_special,
  };
}
