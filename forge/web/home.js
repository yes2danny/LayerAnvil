import { setupShelf } from "./shelf.js";
import { recovery } from "./recovery.js";
const file = document.getElementById("file");
document.getElementById("open").onclick = () => file.click();
file.onchange = async () => {
  try {
    if (!file.files.length) return;
    if (file.files[0].size > 12000000) throw Error("Project exceeds 12 MB.");
    await openProject(JSON.parse(await file.files[0].text()));
  } catch (e) {
    document.getElementById("message").textContent = e.message;
  } finally {
    file.value = "";
  }
};
async function openProject(data) {
  if (!data.kind && "seed" in data && "level" in data && "gap" in data) {
    sessionStorage.setItem("orbit", JSON.stringify(data));
    location.href = "/orbit";
    return;
  }
  if (
    !["product", "creature", "keychain", "builder", "relief"].includes(
      data.kind,
    )
  )
    throw Error("Choose a .forge.json or .orbit.json file.");
  // Transfer the file to the editor without putting its contents in the URL.

  const token = crypto.randomUUID();
  const cache = await caches.open("openforge-import");
  await cache.put("/temporary/" + token, new Response(JSON.stringify(data)));

  location.href =
    data.kind === "product"
      ? "/generate#" + token
      : "/make#" + data.kind + "/" + token;
}

const drafts = document.getElementById("recovery");
async function listDrafts() {
  const entries = await recovery("list");
  drafts.hidden = !entries.length;
  document.getElementById("draftCount").textContent = "· " + entries.length;
  const list = document.getElementById("draftList");
  list.replaceChildren();
  for (const { slot, name, updated } of entries) {
    const row = document.createElement("div");
    row.className = "row";
    const title = document.createElement("span");
    const open = document.createElement("button");
    const discard = document.createElement("button");
    title.textContent =
      (slot === "color" ? "Color draft · " : "") +
      name +
      " · " +
      new Date(updated).toLocaleString();
    open.textContent = "Resume";
    discard.textContent = "Discard";
    discard.className = "link";
    open.onclick = () => recovery("open", slot).then(openProject).catch(report);
    discard.onclick = () => {
      if (confirm("Discard this local recovery copy of " + name + "?"))
        recovery("discard", slot).then(listDrafts).catch(report);
    };
    row.append(title, open, discard);
    list.append(row);
  }
}
function report(err) {
  drafts.hidden = false;
  drafts.open = true;
  document.getElementById("draftError").textContent =
    "Recovery unavailable. " + err.message;
}
window.addEventListener("pageshow", () => listDrafts().catch(report));

const prompt = document.getElementById("prompt");
document.querySelectorAll(".suggestions button:not(#browse)").forEach(
  (el) =>
    (el.onclick = () => {
      prompt.value = el.textContent;
      document.getElementById("launch").requestSubmit();
    }),
);
fetch("/library", {
  method: "POST",
  headers: { "Content-Type": "application/json" },
  body: "{}",
})
  .then((r) => r.json())
  .then((data) => {
    const { names } = data;
    setupShelf(data, (name) => {
      location.href = "/generate?source=" + encodeURIComponent(name);
    });
    const name = names[0];
    prompt.placeholder = "65 mm " + name + " keychain with a 5 mm hole";
    document.getElementById("first").textContent = name + " keychain";
    document.getElementById("second").textContent =
      (data.items.find((item) => item.name !== name)?.name ||
        names.find((n) => n !== name) ||
        "Pebble") + " figure";
  });
