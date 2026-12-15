import { add, type Item } from "./inventory"

const wood: Item = { name = "Wood", count = 5 }
local items = { wood = wood }
local count = items.wood?.count ?? 0

if let item = items.wood then
    print(item.name, count, add(item, 3))
end

export const initial = count
