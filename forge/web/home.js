import { setupShelf } from "./shelf.js";
const file = document.getElementById("file");
document.getElementById("open").onclick = () => file.click();
file.onchange = async () => {
  try {
    if (!file.files.length) return;
    if (file.files[0].size > 12000000) throw Error("Project exceeds 12 MB.");
    const data = JSON.parse(await file.files[0].text());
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
  } catch (e) {
    document.getElementById("message").textContent = e.message;
  } finally {
    file.value = "";
  }
};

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
