package auth

import (
	"context"
	"time"

	"example.com/app/internal/store"
)

// MaxTTL is the longest a session may live.
const MaxTTL time.Duration = 24 * time.Hour

const (
	KindUser = iota
	kindInternal
)

// Session is a logged-in user's session.
type Session struct {
	UserID    string `json:"user_id"`
	ExpiresAt time.Time
	token     string
	store.Record
}

// Refresh issues a new token for the session.
func Refresh(ctx context.Context, s *Session, deviceID string) (Session, error) {
	return *s, nil
}

func refreshLocked(s *Session) {}
