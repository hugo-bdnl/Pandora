/** Vite asset imports (`import url from "...webp"` yields the served URL). */
declare module "*.webp" {
  const url: string;
  export default url;
}
