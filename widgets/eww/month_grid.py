from datetime import date
import calendar

today = date.today()
print(calendar.TextCalendar(calendar.SUNDAY).formatmonth(
    today.year, today.month
))
