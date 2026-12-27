import { mount } from "svelte";
import "remixicon/fonts/remixicon.css";
import "./styles/icons.css";
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/fonts.css";
import App from "./App.svelte";
import { keepNextEpisodes } from "./lib/downloads/nextEpisodes.svelte";
import { startOfflineSupport } from "./lib/offline/offlineSupport.svelte";
import { setupLogging } from "./lib/utils/consoleLogger";
import { isMacOS } from "./lib/utils/platform";

setupLogging();
startOfflineSupport();
keepNextEpisodes();
document.addEventListener("contextmenu", (event) => event.preventDefault());

// lets css leave room for the traffic lights and work around other platforms' webviews
document.documentElement.classList.toggle("macos", isMacOS);

export default mount(App, { target: document.getElementById("app")! });
