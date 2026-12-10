// A dev-only gallery of the full-body figure's builds, outfits and poses, and the three avatar
// styles side by side (not in the build; served by `bun run ui:dev` at /figure.html).
import { mount } from "svelte";
import Gallery from "./Gallery.svelte";

export default mount(Gallery, { target: document.getElementById("app") as HTMLElement });
