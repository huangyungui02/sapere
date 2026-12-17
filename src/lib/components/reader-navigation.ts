export type ReaderNavigation = {
  kind: "book" | "podcast" | "video";
  title: string;
  subtitle?: string;
  image?: string | null;
  count: string;
  selectionLabel: string;
  activeId: string;
  items: {
    id: string;
    title: string;
    overview?: boolean;
    select: () => void;
    removal?: { label: string; request: () => void };
  }[];
};
