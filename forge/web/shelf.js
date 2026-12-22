export function clean(text) {
  return text
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replaceAll("♀", " female ")
    .replaceAll("♂", " male ")
    .replace(/[’']/g, "")
    .replace(/\.(?!\d)/g, " ")
    .replace(/[^\p{L}\p{N}.]+/gu, " ")
    .trim();
}
export function matchSource(input, names, items) {
  const number = input.match(
    /#\s*(\d{1,4})\b|(?:^|\s)(\d{3,4})\b(?!\.\d|\s*(?:mm|colors?|colours?))/i,
  );
  if (number && (items.length || number[0].includes("#"))) {
    const id = Number(number[1] || number[2]);
    const model = items.find((q) => q.number === id);
    if (!model) throw Error("No library entry for #" + id + ".");
    return {
      name: model.name,
      line: " " + clean(input.replace(number[0], " ")) + " ",
    };
  }
  const line = " " + clean(input) + " ";
  const aliases = new Map(items.map((item) => [item.name, item.aliases]));
  const choices = names.flatMap((name) =>
    [name, ...(aliases.get(name) || [])].map((form) => ({
      name,
      term: clean(form),
    })),
  );
  choices.sort((a, b) => b.term.length - a.term.length);
  const found = choices.find(
    (x) => x.term && line.includes(" " + x.term + " "),
  );
  if (found)
    return {
      name: found.name,
      line: line.replace(" " + found.term + " ", " "),
    };
  const pair = items.filter(
    (x) =>
      /[♀♂]/.test(x.name) &&
      line.includes(" " + clean(x.name.slice(0, -1)) + " "),
  );
  if (pair.length > 1)
    throw Error(
      "Choose " +
        pair.map((x) => x.name + " (#" + x.number + ")").join(" or ") +
        ".",
    );
  return { line };
}
export function setupShelf(data, select) {
  const open = document.getElementById("browse");
  if (!data.items.length) return;
  const items = [...data.items].sort((a, b) => a.number - b.number);
  open.hidden = false;
  open.textContent = "Browse " + items.length + " designs";
  const panel = document.createElement("dialog");
  panel.id = "shelf";
  panel.setAttribute("aria-label", "Design library");
  const bar = document.createElement("div");
  const title = document.createElement("h2");
  title.textContent = data.title;
  const close = document.createElement("button");
  close.textContent = "Close";
  close.onclick = () => panel.close();
  const search = document.createElement("input");
  search.type = "search";
  search.placeholder = "Search by name or number";
  search.setAttribute("aria-label", search.placeholder);
  const count = document.createElement("span");
  count.setAttribute("role", "status");
  const grid = document.createElement("div");
  grid.className = "tiles";
  bar.append(title, close, search, count);
  panel.append(bar, grid);
  document.body.append(panel);
  const cards = items.map((item) => {
    const button = document.createElement("button");
    const label = document.createElement("strong");
    const id = document.createElement("small");
    const image = document.createElement("img");
    image.height = 90;
    image.width = 110;
    image.alt = "";
    image.loading = "lazy";
    id.textContent = "#" + String(item.number).padStart(3, "0");
    label.textContent = item.name;
    button.append(id, image, label);
    button.onclick = () => {
      panel.close();
      select(item.name);
    };
    grid.append(button);
    return {
      button,
      image,
      item,
      terms: [item.name, ...item.aliases].map(clean),
    };
  });
  const filter = () => {
    const keyword = clean(search.value);
    let visible = 0;
    for (const { button, item, terms } of cards) {
      const ok =
        !keyword ||
        (/^\d+$/.test(keyword)
          ? item.number === Number(keyword)
          : terms.some((name) => name.includes(keyword)));
      button.hidden = !ok;
      if (ok) visible++;
    }
    count.textContent = visible + " of " + items.length;
    grid.scrollTop = 0;
  };
  search.oninput = filter;
  search.onkeydown = (e) => {
    if (e.key === "Enter") cards.find((c) => !c.button.hidden)?.button.click();
  };
  let fetched = false;
  open.onclick = async () => {
    search.value = "";
    filter();
    panel.showModal();
    search.focus();
    if (fetched) return;
    const res = await fetch("/library", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ previews: true }),
    });
    if (!res.ok) return;
    const thumbs = await res.json();
    for (const { image, item } of cards) {
      if (Object.hasOwn(thumbs, item.name))
        image.src = "data:image/png;base64," + thumbs[item.name];
    }
    fetched = true;
  };
}
