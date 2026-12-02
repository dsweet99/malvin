
See user request at `{{ user_request_path }}`.

{{ code_extra }}

See also trace.jsonl, which contains your work up to this point (which may or may not be substantial), and any notes or artifacts you may have left in {{ workspace_dir }}.

Check `malvin --advice` for a relevant advice.

- If there is a pws_* document in --advice that is relevant to the user request, please read it and add, "Solve all non-trivial PWS (from that list) that are associated with the user request." to your requirements.

- If you find that you're stuck, either b/c the problem is hard or b/c your logs show that you've tried several times (to no avail or
even to only mild improvement), be creative (`malvin --advice creativity`).
- Your task right now is to understand what needs to be done, not to do it.



