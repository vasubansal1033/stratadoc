package util

// Clamp limits v.
func Clamp(v, lo, hi int) int {
	if v < lo {
		return lo
	}
	return v
}
