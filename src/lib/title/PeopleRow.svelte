<script lang="ts">
  import { getImageUrl } from "../api/tmdb";
  import { emitAppEvent } from "../app/events";
  import { connection } from "../offline/connection.svelte";
  import Scroller from "../ui/Scroller.svelte";
  import { plural } from "../utils/format";
  import type { CreditedPerson } from "./credits";
  import { fadeInImage } from "../utils/fadeInImage";
  import "../../styles/title/people.css";

  let { heading, people }: { heading: string; people: CreditedPerson[] } = $props();

  function openPerson({ id, name }: CreditedPerson) {
    emitAppEvent("viewAll", { title: name, type: "all", category: "person", filterId: id });
  }
</script>

{#if people.length > 0}
  <section class="title-row">
    <h2>{heading}</h2>
    <Scroller>
      {#each people as person (person.id)}
        <button
          type="button"
          class="person"
          disabled={connection.offline}
          title={connection.offline ? undefined : `See titles with ${person.name}`}
          onclick={() => openPerson(person)}
        >
          <span class="person-photo">
            {#if person.photo}
              <img src={getImageUrl(person.photo, "w185")} alt="" loading="lazy" decoding="async" {@attach fadeInImage} />
            {:else}
              <i class="ri-user-line" aria-hidden="true"></i>
            {/if}
          </span>
          <strong>{person.name}</strong>
          {#if person.role}<small>{person.role}</small>{/if}
          {#if person.episodeCount > 0}<small>{plural(person.episodeCount, "episode")}</small>{/if}
        </button>
      {/each}
    </Scroller>
  </section>
{/if}
