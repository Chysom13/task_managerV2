export interface RegisterPayload {
  username: string;
  email: string;
  password: string;
}

export interface LoginPayload {
  email: string;
  password: string;
}

export interface UpdateProfilePayload {
  username: string;
}

// Public user information returned by registration and login. `created_at` is
// only provided by the profile endpoints, so it stays optional here.
export interface User {
  id: number;
  username: string;
  email: string;
  created_at?: string;
}

// Full profile returned by GET /auth/me and PATCH /auth/profile.
export interface UserProfile extends User {
  created_at: string;
}

export interface AuthResponse {
  access_token: string;
  token_type: string;
  expires_in: number;
  user: User;
}
