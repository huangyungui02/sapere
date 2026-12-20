import { createContext } from "svelte";
export type ReviewLayout = { setMergeOpen: (open: boolean) => void };
export const [getReviewLayout, setReviewLayout] = createContext<ReviewLayout>();
