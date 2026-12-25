import magnolia from "../../media/subtitle-previews/magnolia.jpg";

interface SubtitlePreview {
  image: string;
  photographer: string;
  photographerUrl: string;
  photoUrl: string;
}

const CREDIT_PARAMS = "utm_source=unsplash&utm_medium=referral&utm_content=creditCopyText";

/** photos the subtitle style is shown on. add one by putting it next to the others */
const PREVIEWS: [SubtitlePreview, ...SubtitlePreview[]] = [
  {
    image: magnolia,
    photographer: "Til Man",
    photographerUrl: `https://unsplash.com/@tlmn?${CREDIT_PARAMS}`,
    photoUrl: `https://unsplash.com/photos/pink-and-white-flowers-during-daytime-5oAJ5KeZxNI?${CREDIT_PARAMS}`,
  },
];

export function randomSubtitlePreview(): SubtitlePreview {
  return PREVIEWS[Math.floor(Math.random() * PREVIEWS.length)] ?? PREVIEWS[0];
}
