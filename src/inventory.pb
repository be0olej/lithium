export type Item = { name: string, count: number }
export const MAX = 64

export function add(item: Item, amount: number): number
    return math.min(MAX, item.count + amount)
end
