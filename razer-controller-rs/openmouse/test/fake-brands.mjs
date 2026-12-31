// Sostituisce js/native-hid/brands.ts nei test: un solo mouse finto.
export const fake = { brand: "Razer", create: () => null };
export const allKnownVendorIds = () => [0x1532];
export const candidatesForDevice = () => [fake];
export const candidatesForVendorId = () => [fake];
export const createCandidateClient = (info, candidate) => candidate.create();
export const dropRetainedClients = () => {};
export const pruneRetainedClients = () => {};
export const isTransportDisconnectError = () => false;
