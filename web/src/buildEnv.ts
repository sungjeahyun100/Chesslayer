export function checkExperimentalBuild(env?: {
  DEV?: boolean;
  VITE_EXPERIMENTAL_BUILD?: string;
  VITE_BUILD_BRANCH?: string;
}): boolean {
  const branch = env?.VITE_BUILD_BRANCH || "";
  return Boolean(
    env?.DEV
    || env?.VITE_EXPERIMENTAL_BUILD === "true"
    || branch.startsWith("version/v")
    || branch.startsWith("hotfix/"),
  );
}

export const isExperimentalBuild = checkExperimentalBuild(import.meta.env);
